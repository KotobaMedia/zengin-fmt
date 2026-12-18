# 全銀フォーマット読み込み・書き込みライブラリ

このライブラリは、全銀フォーマットを Rust の構造体に読み書きするための、`serde` ベースの実装です。

現在は `jba_protocol_pc.pdf` の固定長レコード定義をもとに、主要な 120 バイト系フォーマットと、同 PDF で 200 バイトとして定義されている `振込入金通知` を読み書きできます。

## ワークスペース構成

- `crates/zengin-fmt`: パーサーとシリアライズを提供するライブラリ
- `crates/zengin-cli`: 全銀ファイルを読み込んで JSON を標準出力へ出す最小 CLI (`zengin`)

## 現在の実装範囲

- `zengin_fmt::general_transfer::{File, Header, Detail, Trailer, End}` (`種別コード 21`, 総合振込) を提供
- `zengin_fmt::payroll_transfer::{File, Header, Detail, Trailer, End}` (`種別コード 11/12/71/72`, 給与振込・賞与振込) を提供
- `zengin_fmt::account_transfer::{File, Header, Detail, Trailer, End}` を提供
- `zengin_fmt::account_transfer_result::{File, Header, Detail, Trailer, End}` を提供
- `zengin_fmt::transfer_account_inquiry::{File, Header, Detail, Trailer, End}` (`種別コード 98/99`, 振込口座照会) を提供
- `zengin_fmt::payment_notice::{File, Header, Detail, Trailer, End}` (`種別コード 01`, 振込入金通知) を提供
- `zengin_fmt::ParsedFile` と `zengin_fmt::parse` / `parse_as` で対応ファイルを判別
- `parse_*` 関数でファイル種別を明示して読み込み
- `from_bytes` / `from_bytes_as` で固定長レコードを `serde` 経由で Rust 構造体に復元
- `to_bytes` / `to_bytes_as` で Rust 構造体から固定長レコードを生成
- `Jis` は `JIS8 (JIS X 0201)` として扱い、メモリ上では Unicode の `String` に変換
- 改行あり (`LF` / `CRLF`)・改行なし・EOF (`0x1a`) 付き入力を受理
- 出力形式は `OutputFormat` で明示指定

現時点で書き出しに対応しているのは `Ascii` と `Jis` です。`Ebcdic` は未対応です。

`振込入金通知` は PDF 上では 120 バイトではなく 200 バイトのフォーマット A/B として定義されています。この crate ではその定義どおりに扱います。

`Jis` のテキスト項目は Unicode では半角カナとして保持します。たとえば wire 上の JIS8 バイト列は、Rust 側では `"ﾔﾏﾀﾞﾀﾛｳ"` のような `String` として扱えます。全角カナ・ひらがな・漢字は JIS8 の対象外なので、そのままでは書き出せません。

## 全角カナ・ひらがなの変換

名義は書き出す前に `zengin_fmt::kana` で変換できます。`to_bytes` は名義の変換や項目ごとの使用文字の判定を自動では行いません。

- ひらがな・全角カタカナ → 半角カタカナ（濁点・半濁点は `ﾞ` `ﾟ` に分解）
- 小書き文字（`ャ` `ッ` など）→ 大きい文字（`ﾔ` `ﾂ`）
- 全角英数字 → 半角、英小文字 → 英大文字
- 長音記号 → `-`、全角スペース → 半角スペース

[全銀協仕様書の付録1・注1](https://www.zenginkyo.or.jp/fileadmin/res/abstract/efforts/system/jba_protocol_pc.pdf#page=179) に従い、名義に使える記号は `(` `)` `-` `.` の4種類です。半角スペースも使えます。`to_zengin_kana` と `is_zengin_text` は預金口座振替の預金者名と同じ規則で `ｦ` を除外します。総合振込の受取人名には `NameField::GeneralTransferRecipient` を使ってください。

```rust
use zengin_fmt::kana::{NameField, is_zengin_text, to_zengin_kana};

assert_eq!(to_zengin_kana("やまだ　たろう")?, "ﾔﾏﾀﾞ ﾀﾛｳ");
assert_eq!(to_zengin_kana("キョウト ショウジ")?, "ｷﾖｳﾄ ｼﾖｳｼﾞ");
assert!(is_zengin_text("ｶ)ﾈﾛｷ"));
assert!(NameField::AccountTransferPayer.convert("アヲイ").is_err());
assert_eq!(NameField::GeneralTransferRecipient.convert("アヲイ")?, "ｱｦｲ");
assert!(to_zengin_kana("ヤマダ／タロウ").is_err());
assert!(to_zengin_kana("山田").is_err()); // 漢字は変換できない
# Ok::<(), zengin_fmt::kana::KanaError>(())
```

桁数に合わせて切り詰める場合は `NameField::convert_truncated` を使います。濁点・半濁点が収まらない場合は直前のカナも除くため、たとえば `ガギ` を3バイトに収めると `ｶﾞ` になります。必須項目が空文字やスペースだけの場合は書き出し時にエラーになります。

## 使い方

### 読み込み

```rust
use zengin_fmt::{CodeDivision, OutputFormat, account_transfer, parse_account_transfer, to_bytes};

# let sample = account_transfer::File {
#     header: account_transfer::Header {
#         kind_code: 91,
#         code_division: CodeDivision::Jis,
#         collector_code: "1234567890".into(),
#         collector_name: "ﾃｽﾄｼｭｳｷﾝ".into(),
#         collection_date: "0430".into(),
#         bank_code: "0001".into(),
#         bank_name: "ﾃｽﾄｷﾞﾝｺｳ".into(),
#         branch_code: "123".into(),
#         branch_name: "ﾎﾝﾃﾝ".into(),
#         account_type: 1,
#         account_number: "7654321".into(),
#     },
#     details: vec![account_transfer::Detail {
#         bank_code: "0005".into(),
#         bank_name: "ﾃｽﾄｷﾞﾝｺｳ".into(),
#         branch_code: "001".into(),
#         branch_name: "ｼﾃﾝ".into(),
#         account_type: 1,
#         account_number: "1234567".into(),
#         payer_name: "ﾔﾏﾀﾞﾀﾛｳ".into(),
#         amount: 1200,
#         new_code: "0".into(),
#         customer_number: "00000000001234567890".into(),
#     }],
#     trailer: account_transfer::Trailer {
#         record_count: 1,
#         total_amount: 1200,
#     },
#     end: account_transfer::End,
# };
# let input = to_bytes(&sample, OutputFormat::readable())?;
let file = parse_account_transfer(&input)?;

assert_eq!(file.header.kind_code, 91);
assert_eq!(file.header.collector_name, "ﾃｽﾄｼｭｳｷﾝ");
assert_eq!(file.details.len(), 1);
assert_eq!(file.details[0].payer_name, "ﾔﾏﾀﾞﾀﾛｳ");
assert_eq!(file.details[0].amount, 1200);

# Ok::<(), zengin_fmt::Error>(())
```

### 書き込み

銀行へアップロードする送信用ファイルは `OutputFormat::canonical()` を使ってください。`OutputFormat::readable()` は確認用に改行を入れる形式です。

```rust
use zengin_fmt::{
    CodeDivision, OutputFormat, account_transfer,
    parse_account_transfer, to_bytes,
};

let file = account_transfer::File {
    header: account_transfer::Header {
        kind_code: 91,
        code_division: CodeDivision::Jis,
        collector_code: "1234567890".into(),
        collector_name: "ﾃｽﾄｼｭｳｷﾝ".into(),
        collection_date: "0430".into(),
        bank_code: "0001".into(),
        bank_name: "ﾃｽﾄｷﾞﾝｺｳ".into(),
        branch_code: "123".into(),
        branch_name: "ﾎﾝﾃﾝ".into(),
        account_type: 1,
        account_number: "7654321".into(),
    },
    details: vec![account_transfer::Detail {
        bank_code: "0005".into(),
        bank_name: "ﾃｽﾄｷﾞﾝｺｳ".into(),
        branch_code: "001".into(),
        branch_name: "ｼﾃﾝ".into(),
        account_type: 1,
        account_number: "1234567".into(),
        payer_name: "ﾔﾏﾀﾞﾀﾛｳ".into(),
        amount: 1200,
        new_code: "0".into(),
        customer_number: "00000000001234567890".into(),
    }],
    trailer: account_transfer::Trailer {
        record_count: 1,
        total_amount: 1200,
    },
    end: account_transfer::End,
};

let encoded = to_bytes(&file, OutputFormat::readable())?;
assert!(encoded.iter().any(|byte| *byte >= 0xA1));

let decoded = parse_account_transfer(&encoded)?;

assert_eq!(decoded, file);

# Ok::<(), zengin_fmt::Error>(())
```
