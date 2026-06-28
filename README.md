# rsu-fx

RSU（Restricted Stock Units）のvest時における USD/JPY 為替レート（TTS/TTB/TTM）を三菱UFJ銀行から取得し、Google Sheetsに記録するCLIツールです。確定申告での利用を想定しています。

## 機能

- 三菱UFJ銀行の過去為替レート（TTS/TTB/TTM）を自動取得
- CSVファイルまたは手動入力でvest情報を指定
- Google Spreadsheetを自動作成し、結果を新規シートに記録
- 同一vest日の重複レコードはスキップ

## 出力形式

| vest日 | 株数 | 株価(USD) | TTS | TTB | TTM | 円換算額(TTM基準) |
|--------|------|-----------|-----|-----|-----|------------------|

## セットアップ

### 1. Google Cloud 設定

1. [Google Cloud Console](https://console.cloud.google.com/) でプロジェクトを作成
2. **Google Sheets API** と **Google Drive API** を有効化
3. 認証情報 → OAuth 2.0 クライアントID → **デスクトップアプリ** で作成
4. JSONをダウンロードし、プロジェクトルートに `client_secret.json` として配置

### 2. ビルド

```bash
cargo build --release
```

## 使い方

### CSVから一括登録（初回）

```bash
rsu-fx import --csv input.csv --create-spreadsheet "RSU為替記録"
```

初回実行時にブラウザでGoogle認証が求められます。認証後、Spreadsheet IDが `~/.config/rsu-fx/config.toml` に自動保存されます。

### CSVから一括登録（2回目以降）

```bash
rsu-fx import --csv input.csv
```

### 手動で1件登録

```bash
rsu-fx add --date 2024-06-01 --price 180.50 --shares 10
```

## CSVフォーマット

```csv
date,price_usd,shares
2024-06-01,180.50,10
2024-09-01,175.20,10
```

| 列 | 形式 | 説明 |
|----|------|------|
| `date` | `YYYY-MM-DD` | vest日 |
| `price_usd` | 数値 | vest時の株価（USD） |
| `shares` | 数値 | vest株数 |

## 注意事項

- `client_secret.json` と `token_cache.json` はGitで管理しないでください（`.gitignore` 設定済み）
- 為替レートは三菱UFJ銀行の公開データを使用しています。確定申告での利用に際しては、税理士等にご確認ください
