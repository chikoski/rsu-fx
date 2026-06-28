mod config;
mod csv_input;
mod forex;
mod sheets;

use anyhow::{bail, Result};
use chrono::NaiveDate;
use clap::{Args, Parser, Subcommand};
use sheets::SheetsClient;

#[derive(Parser)]
#[command(name = "rsu-fx", about = "RSU vest時の為替情報をGoogle Sheetsに記録")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// CSVファイルからvest情報を読み込んで記録
    Import(ImportArgs),
    /// 1件のvest情報を手動入力して記録
    Add(AddArgs),
}

#[derive(Args)]
struct ImportArgs {
    /// 入力CSVファイルパス（列: date, price_usd, shares）
    #[arg(short, long)]
    csv: String,

    /// 初回実行時: スプレッドシートを新規作成するタイトル
    #[arg(long)]
    create_spreadsheet: Option<String>,
}

#[derive(Args)]
struct AddArgs {
    /// vest日 (YYYY-MM-DD)
    #[arg(long)]
    date: NaiveDate,

    /// vest時の株価 (USD)
    #[arg(long)]
    price: f64,

    /// vest株数
    #[arg(long)]
    shares: f64,

    /// 初回実行時: スプレッドシートを新規作成するタイトル
    #[arg(long)]
    create_spreadsheet: Option<String>,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    let client = SheetsClient::new().await?;
    let mut cfg = config::load()?;

    match cli.command {
        Command::Import(args) => {
            let spreadsheet_id = resolve_spreadsheet_id(
                &client,
                &mut cfg,
                args.create_spreadsheet.as_deref(),
            )
            .await?;

            client.ensure_sheet(&spreadsheet_id).await?;
            let existing = client.existing_dates(&spreadsheet_id).await?;

            let records = csv_input::read(&args.csv)?;
            for rec in records {
                if existing.contains(&rec.date) {
                    println!("スキップ (既存): {}", rec.date);
                    continue;
                }
                let rate = forex::fetch(rec.date)?;
                client
                    .append_row(&spreadsheet_id, rec.date, rec.shares, rec.price_usd, &rate)
                    .await?;
                println!(
                    "追加: {} | 株数={} | 株価=${:.2} | TTM={:.2} | 円換算={:.0}円",
                    rec.date,
                    rec.shares,
                    rec.price_usd,
                    rate.ttm,
                    rec.shares * rec.price_usd * rate.ttm
                );
            }
        }

        Command::Add(args) => {
            let spreadsheet_id = resolve_spreadsheet_id(
                &client,
                &mut cfg,
                args.create_spreadsheet.as_deref(),
            )
            .await?;

            client.ensure_sheet(&spreadsheet_id).await?;
            let existing = client.existing_dates(&spreadsheet_id).await?;

            if existing.contains(&args.date) {
                println!("スキップ (既存): {}", args.date);
                return Ok(());
            }

            let rate = forex::fetch(args.date)?;
            client
                .append_row(&spreadsheet_id, args.date, args.shares, args.price, &rate)
                .await?;
            println!(
                "追加: {} | 株数={} | 株価=${:.2} | TTM={:.2} | 円換算={:.0}円",
                args.date,
                args.shares,
                args.price,
                rate.ttm,
                args.shares * args.price * rate.ttm
            );
        }
    }

    Ok(())
}

async fn resolve_spreadsheet_id(
    client: &SheetsClient,
    cfg: &mut config::Config,
    create_title: Option<&str>,
) -> Result<String> {
    if let Some(id) = &cfg.spreadsheet_id {
        return Ok(id.clone());
    }

    let title = match create_title {
        Some(t) => t,
        None => bail!(
            "スプレッドシートIDが未設定です。初回は --create-spreadsheet <タイトル> を指定してください。"
        ),
    };

    let id = client.create_spreadsheet(title).await?;
    println!("スプレッドシートを作成しました: {}", id);
    cfg.spreadsheet_id = Some(id.clone());
    config::save(cfg)?;
    Ok(id)
}
