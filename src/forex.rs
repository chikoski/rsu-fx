use anyhow::{bail, Context, Result};
use chrono::NaiveDate;
use scraper::{Html, Selector};

#[derive(Debug)]
pub struct ForexRate {
    pub tts: f64,
    pub ttb: f64,
    pub ttm: f64,
}

pub fn fetch(date: NaiveDate) -> Result<ForexRate> {
    // 三菱UFJ銀行の過去為替レート照会（USD/JPY）
    let url = format!(
        "https://www.murc-kawasesouba.jp/fx/past_3month.php?id={}",
        date.format("%Y%m%d")
    );

    let client = reqwest::blocking::Client::builder()
        .user_agent("Mozilla/5.0")
        .build()?;

    let html = client.get(&url).send()?.text()?;
    parse_rate(&html, date)
}

fn parse_rate(html: &str, date: NaiveDate) -> Result<ForexRate> {
    let document = Html::parse_document(html);

    // テーブル行を探してUSD行を特定
    let row_selector = Selector::parse("table tr").unwrap();
    let cell_selector = Selector::parse("td").unwrap();

    let date_str = date.format("%Y/%m/%d").to_string();

    for row in document.select(&row_selector) {
        let cells: Vec<String> = row
            .select(&cell_selector)
            .map(|c| c.text().collect::<String>().trim().to_string())
            .collect();

        // 日付列がマッチする行で通貨がUSDのものを探す
        if cells.len() >= 5 && cells[0].contains(&date_str) && cells[1].contains("USD") {
            let ttb = parse_rate_cell(&cells[2])?;
            let ttm = parse_rate_cell(&cells[3])?;
            let tts = parse_rate_cell(&cells[4])?;
            return Ok(ForexRate { tts, ttb, ttm });
        }
    }

    bail!("為替レートが見つかりませんでした: {}", date)
}

fn parse_rate_cell(s: &str) -> Result<f64> {
    s.replace(",", "")
        .parse::<f64>()
        .with_context(|| format!("レート値のパースに失敗: {}", s))
}
