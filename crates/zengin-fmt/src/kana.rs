//! 全銀フォーマットの名義用半角カナへの変換。
//!
//! [全銀協仕様書の付録1・注1](https://www.zenginkyo.or.jp/fileadmin/res/abstract/efforts/system/jba_protocol_pc.pdf#page=179)
//! に従い、名義に使える文字を業務・項目ごとに判定します。関数形式では
//! 預金口座振替の預金者名の規則を使います。総合振込の受取人名には
//! [`NameField::GeneralTransferRecipient`] を指定すると `ｦ` も使えます。
//!
//! - ひらがな・全角カタカナ → 半角カタカナ（濁点・半濁点は `ﾞ` `ﾟ` に分解）
//! - 小書き文字（`ァ` `ッ` `ャ` など）→ 大きい文字（`ｱ` `ﾂ` `ﾔ`）
//! - 全角英数字・括弧 → 半角、英小文字 → 英大文字
//! - 長音記号・各種ダッシュ → `-`、全角スペース → 半角スペース、`。` `・` → `.`
//!
//! ```
//! use zengin_fmt::kana::{NameField, to_zengin_kana};
//!
//! assert_eq!(to_zengin_kana("ヤマダ　タロウ").unwrap(), "ﾔﾏﾀﾞ ﾀﾛｳ");
//! assert_eq!(NameField::GeneralTransferRecipient.convert("アヲイ").unwrap(), "ｱｦｲ");
//! assert!(NameField::AccountTransferPayer.convert("アヲイ").is_err());
//! assert!(to_zengin_kana("山田").is_err());
//! ```

use std::fmt;

/// 変換できない文字があったときのエラー。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KanaError {
    /// 変換できなかった文字。
    pub ch: char,
    /// 入力中の位置（0 始まり、文字単位）。
    pub index: usize,
}

impl fmt::Display for KanaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "character {:?} at index {} cannot be converted to Zengin half-width kana",
            self.ch, self.index
        )
    }
}

impl std::error::Error for KanaError {}

const FULL_BASE: &str =
    "アイウエオカキクケコサシスセソタチツテトナニヌネノハヒフヘホマミムメモヤユヨラリルレロワヲン";
const HALF_BASE: &str = "ｱｲｳｴｵｶｷｸｹｺｻｼｽｾｿﾀﾁﾂﾃﾄﾅﾆﾇﾈﾉﾊﾋﾌﾍﾎﾏﾐﾑﾒﾓﾔﾕﾖﾗﾘﾙﾚﾛﾜｦﾝ";
const VOICED: &str = "ガギグゲゴザジズゼゾダヂヅデドバビブベボヴヷヸヹヺ";
const VOICED_BASE: &str = "ｶｷｸｹｺｻｼｽｾｿﾀﾁﾂﾃﾄﾊﾋﾌﾍﾎｳﾜｲｴｦ";
const SEMI_VOICED: &str = "パピプペポ";
const SEMI_VOICED_BASE: &str = "ﾊﾋﾌﾍﾎ";
const SMALL: &str = "ァィゥェォッャュョヮヵヶ";
const SMALL_BASE: &str = "ｱｲｳｴｵﾂﾔﾕﾖﾜｶｹ";
const HALF_SMALL: &str = "ｧｨｩｪｫｯｬｭｮ";
const HALF_SMALL_BASE: &str = "ｱｲｳｴｵﾂﾔﾕﾖ";

const DAKUTEN: char = 'ﾞ';
const HANDAKUTEN: char = 'ﾟ';

fn lookup(table: &str, base: &str, c: char) -> Option<char> {
    table
        .chars()
        .position(|t| t == c)
        .and_then(|i| base.chars().nth(i))
}

/// 名義の用途。店舗名や EDI 情報には別の文字制限があります。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameField {
    /// 預金口座振替の預金者名（`account_transfer::Detail::payer_name`）。
    AccountTransferPayer,
    /// 総合振込の受取人名（`general_transfer::Detail::recipient_name`）。
    GeneralTransferRecipient,
}

impl NameField {
    /// 変換後の文字がこの名義に使用できるか判定します。
    pub fn is_valid_char(self, c: char) -> bool {
        match c {
            'ｦ' => self == Self::GeneralTransferRecipient,
            'ｱ'..='ﾝ' | DAKUTEN | HANDAKUTEN => true,
            '0'..='9' | 'A'..='Z' | ' ' | '(' | ')' | '-' | '.' => true,
            _ => false,
        }
    }

    /// 文字種のみを判定します。必須項目の空欄や桁数は書き出し時に検査されます。
    pub fn is_valid_text(self, text: &str) -> bool {
        text.chars().all(|c| self.is_valid_char(c))
    }

    /// 名義を半角カナに変換します。変換後は JIS8 で1文字1バイトです。
    pub fn convert(self, input: &str) -> Result<String, KanaError> {
        let mut out = String::with_capacity(input.len());
        for (index, ch) in input.chars().enumerate() {
            let (base, mark) = convert_char(ch);
            if !self.is_valid_char(base) {
                return Err(KanaError { ch, index });
            }
            out.push(base);
            if let Some(mark) = mark {
                out.push(mark);
            }
        }
        Ok(out)
    }

    /// 入力全体を変換後、JIS8 で `width` バイト以内に切り詰めます。
    /// カナと濁点・半濁点の間で切れる場合は、直前のカナも除きます。
    pub fn convert_truncated(self, input: &str, width: usize) -> Result<String, KanaError> {
        let mut converted = self.convert(input)?;
        if let Some((end, next)) = converted.char_indices().nth(width) {
            converted.truncate(end);
            if matches!(next, DAKUTEN | HANDAKUTEN)
                && converted.ends_with(|c| matches!(c, 'ｦ' | 'ｱ'..='ﾝ'))
            {
                converted.pop();
            }
        }
        Ok(converted)
    }
}

/// 預金口座振替の預金者名で使える文字か判定します。
pub fn is_zengin_char(c: char) -> bool {
    NameField::AccountTransferPayer.is_valid_char(c)
}

/// 文字列がすべて [`is_zengin_char`] の文字か判定します。
pub fn is_zengin_text(s: &str) -> bool {
    NameField::AccountTransferPayer.is_valid_text(s)
}

/// 預金口座振替の預金者名を半角カナに変換します。他の用途は [`NameField`] を参照してください。
pub fn to_zengin_kana(input: &str) -> Result<String, KanaError> {
    NameField::AccountTransferPayer.convert(input)
}

/// [`to_zengin_kana`] の結果を JIS8 で `width` バイト以内に切り詰めます。
/// カナと濁点・半濁点は一緒に扱います。
pub fn to_zengin_kana_truncated(input: &str, width: usize) -> Result<String, KanaError> {
    NameField::AccountTransferPayer.convert_truncated(input, width)
}

// 変換後に用途ごとの文字制限を判定できるよう、基底文字と濁点・半濁点を返す。
fn convert_char(c: char) -> (char, Option<char>) {
    let c = match c {
        '\u{3041}'..='\u{3096}' => char::from_u32(c as u32 + 0x60).unwrap_or(c),
        _ => c,
    };

    if let Some(base) = lookup(FULL_BASE, HALF_BASE, c) {
        return (base, None);
    }
    if let Some(base) = lookup(VOICED, VOICED_BASE, c) {
        return (base, Some(DAKUTEN));
    }
    if let Some(base) = lookup(SEMI_VOICED, SEMI_VOICED_BASE, c) {
        return (base, Some(HANDAKUTEN));
    }
    if let Some(base) =
        lookup(SMALL, SMALL_BASE, c).or_else(|| lookup(HALF_SMALL, HALF_SMALL_BASE, c))
    {
        return (base, None);
    }

    let mapped = match c {
        'ヰ' => 'ｲ',
        'ヱ' => 'ｴ',
        // 濁点・半濁点（結合文字・単独文字・半角）
        '\u{3099}' | '\u{309B}' | 'ﾞ' => DAKUTEN,
        '\u{309A}' | '\u{309C}' | 'ﾟ' => HANDAKUTEN,
        // 長音・ダッシュ類
        'ー' | 'ｰ' | '‐' | '‑' | '‒' | '–' | '—' | '―' | '−' | '─' | '－' => {
            '-'
        }
        '。' | '｡' | '・' | '･' => '.',
        // 空白
        '\u{3000}' | '\t' => ' ',
        // 全角 ASCII → 半角
        '\u{FF01}'..='\u{FF5E}' => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
        _ => c,
    };
    (mapped.to_ascii_uppercase(), None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_are_aligned() {
        assert_eq!(FULL_BASE.chars().count(), HALF_BASE.chars().count());
        assert_eq!(VOICED.chars().count(), VOICED_BASE.chars().count());
        assert_eq!(
            SEMI_VOICED.chars().count(),
            SEMI_VOICED_BASE.chars().count()
        );
        assert_eq!(SMALL.chars().count(), SMALL_BASE.chars().count());
        assert_eq!(HALF_SMALL.chars().count(), HALF_SMALL_BASE.chars().count());
    }

    #[test]
    fn katakana_and_hiragana() {
        assert_eq!(to_zengin_kana("ヤマダ タロウ").unwrap(), "ﾔﾏﾀﾞ ﾀﾛｳ");
        assert_eq!(to_zengin_kana("やまだ　たろう").unwrap(), "ﾔﾏﾀﾞ ﾀﾛｳ");
        assert_eq!(to_zengin_kana("パピプペポ").unwrap(), "ﾊﾟﾋﾟﾌﾟﾍﾟﾎﾟ");
        assert_eq!(to_zengin_kana("ヴァイオリン").unwrap(), "ｳﾞｱｲｵﾘﾝ");
        assert_eq!(to_zengin_kana("ゔぁ").unwrap(), "ｳﾞｱ");
    }

    #[test]
    fn wo_depends_on_the_name_field() {
        let recipient = NameField::GeneralTransferRecipient;
        let payer = NameField::AccountTransferPayer;
        assert!(recipient.is_valid_text("ｱｦｲ"));
        assert!(!payer.is_valid_text("ｱｦｲ"));
        assert!(!is_zengin_char('ｦ'));
        for ch in ['ヲ', 'を', 'ｦ'] {
            let name = format!("ア{ch}イ");
            assert_eq!(recipient.convert(&name).unwrap(), "ｱｦｲ");
            assert_eq!(payer.convert(&name), Err(KanaError { ch, index: 1 }));
            assert!(to_zengin_kana(&name).is_err());
        }
        assert_eq!(recipient.convert_truncated("アヲイ", 2).unwrap(), "ｱｦ");
        assert!(payer.convert_truncated("アヲイ", 1).is_err());
    }

    #[test]
    fn small_kana_become_large() {
        assert_eq!(to_zengin_kana("キョウト ショウジ").unwrap(), "ｷﾖｳﾄ ｼﾖｳｼﾞ");
        assert_eq!(to_zengin_kana("ハットリ").unwrap(), "ﾊﾂﾄﾘ");
        assert_eq!(to_zengin_kana("ｷｮｳﾄ").unwrap(), "ｷﾖｳﾄ");
        assert_eq!(to_zengin_kana("ヶ").unwrap(), "ｹ");
    }

    #[test]
    fn combining_marks() {
        // 結合文字の濁点（NFD で入ってくる場合）
        assert_eq!(to_zengin_kana("カ\u{3099}").unwrap(), "ｶﾞ");
        assert_eq!(to_zengin_kana("ハ\u{309A}").unwrap(), "ﾊﾟ");
        assert_eq!(to_zengin_kana("ｶﾞ").unwrap(), "ｶﾞ");
    }

    #[test]
    fn voiced_kana_are_consistent_across_unicode_forms() {
        for (composed, decomposed, expected) in [
            ("ヷ", "ワ\u{3099}", "ﾜﾞ"),
            ("ヸ", "ヰ\u{3099}", "ｲﾞ"),
            ("ヹ", "ヱ\u{3099}", "ｴﾞ"),
            ("ヺ", "ヲ\u{3099}", "ｦﾞ"),
        ] {
            for input in [composed, decomposed] {
                assert_eq!(
                    NameField::GeneralTransferRecipient.convert(input).unwrap(),
                    expected
                );
                if composed == "ヺ" {
                    assert!(to_zengin_kana(input).is_err());
                } else {
                    assert_eq!(to_zengin_kana(input).unwrap(), expected);
                }
            }
        }
    }

    #[test]
    fn ascii_and_symbols() {
        assert_eq!(to_zengin_kana("ＡＢＣ　ｓｈｏｐ").unwrap(), "ABC SHOP");
        assert_eq!(to_zengin_kana("ｶ)ﾈﾛｷ ﾗﾎﾞ").unwrap(), "ｶ)ﾈﾛｷ ﾗﾎﾞ");
        assert_eq!(to_zengin_kana("（カ）サンプル").unwrap(), "(ｶ)ｻﾝﾌﾟﾙ");
        assert_eq!(to_zengin_kana("コーポ・ネロキ").unwrap(), "ｺ-ﾎﾟ.ﾈﾛｷ");
        assert_eq!(to_zengin_kana("（Ａ）－１２３。").unwrap(), "(A)-123.");
    }

    #[test]
    fn rejects_disallowed_name_symbols_before_and_after_width_conversion() {
        assert_eq!(
            to_zengin_kana("ヤマダ／タロウ"),
            Err(KanaError {
                ch: '／', index: 3
            })
        );
        for field in [
            NameField::AccountTransferPayer,
            NameField::GeneralTransferRecipient,
        ] {
            assert!(field.is_valid_text("()-. "));
            for ch in "/,\\｢｣／，＼「」、､￥¥".chars() {
                assert!(!field.is_valid_char(ch));
                assert!(field.convert(&ch.to_string()).is_err(), "{ch}");
            }
        }
    }

    #[test]
    fn rejects_unconvertible() {
        assert_eq!(
            to_zengin_kana("山田").unwrap_err(),
            KanaError {
                ch: '山', index: 0
            }
        );
        assert_eq!(
            to_zengin_kana("ﾀﾛｳ!").unwrap_err(),
            KanaError { ch: '!', index: 3 }
        );
        assert!(to_zengin_kana("a@b").is_err());
    }

    #[test]
    fn output_is_always_zengin_text() {
        let samples = ["ぎゃっと", "ヴィヴィ", "ＡｂＣ－１", "ﾊﾟｰﾄﾅｰ", "ゐゑ"];
        for s in samples {
            let out = to_zengin_kana(s).unwrap();
            assert!(is_zengin_text(&out), "{s} -> {out}");
        }
    }

    #[test]
    fn truncation() {
        assert_eq!(to_zengin_kana_truncated("ガギグ", 3).unwrap(), "ｶﾞ");
        assert_eq!(to_zengin_kana_truncated("ガ", 0).unwrap(), "");
        assert_eq!(to_zengin_kana_truncated("ガ", 1).unwrap(), "");
        assert_eq!(to_zengin_kana_truncated("ガ", 2).unwrap(), "ｶﾞ");
        for ending in ["ガ", "カ\u{3099}", "ｶﾞ", "パ", "ハ\u{309A}", "ﾊﾟ"] {
            let prefix = "A".repeat(29);
            let name = format!("{prefix}{ending}");
            assert_eq!(to_zengin_kana_truncated(&name, 30).unwrap(), prefix);
        }
        assert_eq!(to_zengin_kana_truncated("アイ", 30).unwrap(), "ｱｲ");
    }
}
