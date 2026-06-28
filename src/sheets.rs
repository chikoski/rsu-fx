use anyhow::{Context, Result};
use chrono::NaiveDate;
use google_sheets4::api::{
    AddSheetRequest, BatchUpdateSpreadsheetRequest, Request, SheetProperties,
    Spreadsheet, SpreadsheetProperties, ValueRange,
};
use google_sheets4::{hyper_rustls, hyper_util, Sheets};
use yup_oauth2::{InstalledFlowAuthenticator, InstalledFlowReturnMethod};

use crate::forex::ForexRate;

const SHEET_NAME: &str = "RSU為替記録";
const HEADERS: &[&str] = &["vest日", "株数", "株価(USD)", "TTS", "TTB", "TTM", "円換算額(TTM基準)"];

type HttpsConnector = hyper_rustls::HttpsConnector<hyper_util::client::legacy::connect::HttpConnector>;

pub struct SheetsClient {
    hub: Sheets<HttpsConnector>,
}

impl SheetsClient {
    pub async fn new() -> Result<Self> {
        let secret = yup_oauth2::read_application_secret("client_secret.json")
            .await
            .context("client_secret.json が見つかりません。Google Cloud ConsoleからOAuth2クライアントIDをダウンロードしてください")?;

        let auth = InstalledFlowAuthenticator::builder(secret, InstalledFlowReturnMethod::HTTPRedirect)
            .persist_tokens_to_disk("token_cache.json")
            .build()
            .await?;

        let client = hyper_util::client::legacy::Client::builder(
            hyper_util::rt::TokioExecutor::new(),
        )
        .build(
            hyper_rustls::HttpsConnectorBuilder::new()
                .with_native_roots()?
                .https_or_http()
                .enable_http1()
                .build(),
        );

        let hub = Sheets::new(client, auth);
        Ok(Self { hub })
    }

    pub async fn create_spreadsheet(&self, title: &str) -> Result<String> {
        let spreadsheet = Spreadsheet {
            properties: Some(SpreadsheetProperties {
                title: Some(title.to_string()),
                ..Default::default()
            }),
            ..Default::default()
        };

        let (_, result) = self.hub.spreadsheets().create(spreadsheet).doit().await?;
        result.spreadsheet_id.context("Spreadsheet IDの取得に失敗")
    }

    pub async fn ensure_sheet(&self, spreadsheet_id: &str) -> Result<()> {
        // シートが既に存在するか確認
        let (_, spreadsheet) = self
            .hub
            .spreadsheets()
            .get(spreadsheet_id)
            .doit()
            .await?;

        let exists = spreadsheet
            .sheets
            .unwrap_or_default()
            .iter()
            .any(|s| {
                s.properties
                    .as_ref()
                    .and_then(|p| p.title.as_deref())
                    == Some(SHEET_NAME)
            });

        if !exists {
            let req = BatchUpdateSpreadsheetRequest {
                requests: Some(vec![Request {
                    add_sheet: Some(AddSheetRequest {
                        properties: Some(SheetProperties {
                            title: Some(SHEET_NAME.to_string()),
                            ..Default::default()
                        }),
                    }),
                    ..Default::default()
                }]),
                ..Default::default()
            };
            self.hub
                .spreadsheets()
                .batch_update(req, spreadsheet_id)
                .doit()
                .await?;

            // ヘッダー行を書き込む
            self.write_row(spreadsheet_id, 1, HEADERS.iter().map(|s| s.to_string()).collect())
                .await?;
        }

        Ok(())
    }

    pub async fn existing_dates(&self, spreadsheet_id: &str) -> Result<Vec<NaiveDate>> {
        let range = format!("{}!A2:A", SHEET_NAME);
        let result = self
            .hub
            .spreadsheets()
            .values_get(spreadsheet_id, &range)
            .doit()
            .await;

        match result {
            Ok((_, vr)) => {
                let dates = vr
                    .values
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(|row| {
                        row.into_iter().next().and_then(|v| {
                            v.as_str().and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
                        })
                    })
                    .collect();
                Ok(dates)
            }
            Err(_) => Ok(vec![]),
        }
    }

    pub async fn append_row(
        &self,
        spreadsheet_id: &str,
        date: NaiveDate,
        shares: f64,
        price_usd: f64,
        rate: &ForexRate,
    ) -> Result<()> {
        let jpy = shares * price_usd * rate.ttm;
        let row = vec![
            date.format("%Y-%m-%d").to_string(),
            shares.to_string(),
            format!("{:.2}", price_usd),
            format!("{:.2}", rate.tts),
            format!("{:.2}", rate.ttb),
            format!("{:.2}", rate.ttm),
            format!("{:.0}", jpy),
        ];

        // 次の空き行番号を取得
        let existing = self.existing_dates(spreadsheet_id).await?;
        let next_row = existing.len() + 2; // 1行目はヘッダー

        self.write_row(spreadsheet_id, next_row, row).await
    }

    async fn write_row(
        &self,
        spreadsheet_id: &str,
        row_num: usize,
        values: Vec<String>,
    ) -> Result<()> {
        let range = format!("{}!A{}", SHEET_NAME, row_num);
        let vr = ValueRange {
            range: Some(range.clone()),
            values: Some(vec![values
                .into_iter()
                .map(|v| serde_json::Value::String(v))
                .collect()]),
            ..Default::default()
        };

        self.hub
            .spreadsheets()
            .values_update(vr, spreadsheet_id, &range)
            .value_input_option("USER_ENTERED")
            .doit()
            .await?;

        Ok(())
    }
}
