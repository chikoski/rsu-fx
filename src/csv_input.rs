use anyhow::Result;
use chrono::NaiveDate;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct VestRecord {
    pub date: NaiveDate,
    pub price_usd: f64,
    pub shares: f64,
}

pub fn read(path: &str) -> Result<Vec<VestRecord>> {
    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(true)
        .from_path(path)?;

    let mut records = Vec::new();
    for result in rdr.deserialize() {
        let record: VestRecord = result?;
        records.push(record);
    }
    Ok(records)
}
