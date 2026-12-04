//! 全銀フォーマットで使える半角カナへの変換。
//!
//! 受取人名・依頼人名などの JIS8 項目には、半角カナ・英大文字・数字と一部の記号しか
//! 書き込めません。一方、業務システムが持っている名前は全角カナやひらがな、
//! 全角英数字であることがほとんどです。[`to_zengin_kana`] はそれらを
//! 全銀で使える文字に変換します。
//!
//! - ひらがな・全角カタカナ → 半角カタカナ（濁点・半濁点は `ﾞ` `ﾟ` に分解）
//! - 小書き文字（`ァ` `ッ` `ャ` など）→ 大きい文字（`ｱ` `ﾂ` `ﾔ`）
//! - 全角英数字・記号 → 半角、英小文字 → 英大文字
//! - 長音記号・各種ダッシュ → `-`、全角スペース → 半角スペース
//! - `、` → `,`、`。` `・` → `.`、`「」` → `｢｣`、`￥` → `\`（JIS8 では `¥`）
//!
//! 変換できない文字（漢字など）があればエラーになります。
//!
//! ```
//! use zengin_fmt::kana::to_zengin_kana;
//!
//! assert_eq!(to_zengin_kana("ヤマダ　タロウ").unwrap(), "ﾔﾏﾀﾞ ﾀﾛｳ");
//! assert_eq!(to_zengin_kana("きょうと しょうじ").unwrap(), "ｷﾖｳﾄ ｼﾖｳｼﾞ");
//! assert_eq!(to_zengin_kana("ｶ)ﾈﾛｷ").unwrap(), "ｶ)ﾈﾛｷ");
//! assert_eq!(to_zengin_kana("ＡＢＣ　ｓｈｏｐ").unwrap(), "ABC SHOP");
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
const VOICED: &str = "ガギグゲゴザジズゼゾダヂヅデドバビブベボ";
const VOICED_BASE: &str = "カキクケコサシスセソタチツテトハヒフヘホ";
const SEMI_VOICED: &str = "パピプペポ";
const SEMI_VOICED_BASE: &str = "ハヒフヘホ";
const SMALL: &str = "ァィゥェォッャュョヮヵヶ";
const SMALL_BASE: &str = "アイウエオツヤユヨワカケ";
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

/// 全角カタカナ1文字（清音）を半角に。
fn half_base(c: char) -> Option<char> {
    lookup(FULL_BASE, HALF_BASE, c)
}

/// 全銀フォーマットの JIS8 項目で一般に使える文字か。
///
/// 半角カナ（小書きを除く）・`ﾞ` `ﾟ`・英大文字・数字・半角スペースと、
/// 記号 `( ) - . / , \ ｢ ｣`（`\` は JIS8 では `¥`）を使える文字とします。
/// 金融機関によっては、さらに制限がある場合があります。
pub fn is_zengin_char(c: char) -> bool {
    matches!(c,
        '0'..='9' | 'A'..='Z' | ' '
        | '(' | ')' | '-' | '.' | '/' | ',' | '\\'
        | '｢' | '｣'
        | 'ｦ' | 'ｱ'..='ﾝ' | 'ﾞ' | 'ﾟ'
    )
}

/// 文字列がすべて [`is_zengin_char`] の文字か。
pub fn is_zengin_text(s: &str) -> bool {
    s.chars().all(is_zengin_char)
}

/// 1文字を変換して `out` に追加する。変換できなければ `false`。
fn push_converted(c: char, out: &mut String) -> bool {
    // ひらがな → カタカナ
    let c = match c {
        '\u{3041}'..='\u{3096}' => char::from_u32(c as u32 + 0x60).unwrap_or(c),
        _ => c,
    };

    if let Some(h) = half_base(c) {
        out.push(h);
        return true;
    }
    if let Some(base) = lookup(VOICED, VOICED_BASE, c) {
        out.push(half_base(base).expect("voiced base is in table"));
        out.push(DAKUTEN);
        return true;
    }
    if let Some(base) = lookup(SEMI_VOICED, SEMI_VOICED_BASE, c) {
        out.push(half_base(base).expect("semi-voiced base is in table"));
        out.push(HANDAKUTEN);
        return true;
    }
    if let Some(base) = lookup(SMALL, SMALL_BASE, c) {
        out.push(half_base(base).expect("small base is in table"));
        return true;
    }
    if let Some(h) = lookup(HALF_SMALL, HALF_SMALL_BASE, c) {
        out.push(h);
        return true;
    }

    let mapped = match c {
        'ヴ' => {
            out.push('ｳ');
            DAKUTEN
        }
        'ヰ' => 'ｲ',
        'ヱ' => 'ｴ',
        // 濁点・半濁点（結合文字・単独文字・半角）
        '\u{3099}' | '\u{309B}' | 'ﾞ' => DAKUTEN,
        '\u{309A}' | '\u{309C}' | 'ﾟ' => HANDAKUTEN,
        // 長音・ダッシュ類
        'ー' | 'ｰ' | '‐' | '‑' | '‒' | '–' | '—' | '―' | '−' | '─' | '－' => {
            '-'
        }
        // 句読点・括弧
        '、' | '､' => ',',
        '。' | '｡' | '・' | '･' => '.',
        '「' | '｢' => '｢',
        '」' | '｣' => '｣',
        '￥' | '¥' => '\\',
        // 空白
        '\u{3000}' | '\t' => ' ',
        // 全角 ASCII → 半角
        '\u{FF01}'..='\u{FF5E}' => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
        _ => c,
    };
    let mapped = mapped.to_ascii_uppercase();
    if is_zengin_char(mapped) {
        out.push(mapped);
        true
    } else {
        false
    }
}

/// 全銀フォーマットで使える半角カナ文字列に変換します。
///
/// 変換後の文字はすべて JIS8 で1バイトなので、項目の桁数との比較には
/// `chars().count()` が使えます。
pub fn to_zengin_kana(input: &str) -> Result<String, KanaError> {
    let mut out = String::with_capacity(input.len());
    for (index, ch) in input.chars().enumerate() {
        if !push_converted(ch, &mut out) {
            return Err(KanaError { ch, index });
        }
    }
    Ok(out)
}

/// [`to_zengin_kana`] の結果を `width` 文字に切り詰めます（項目の桁数に合わせる用途）。
///
/// 濁点・半濁点の直前で切れる場合も、文字数どおりに切ります
/// （`ｶﾞ` が `ｶ` だけになることがあります）。
pub fn to_zengin_kana_truncated(input: &str, width: usize) -> Result<String, KanaError> {
    let converted = to_zengin_kana(input)?;
    Ok(converted.chars().take(width).collect())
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
        assert_eq!(to_zengin_kana("ヲ").unwrap(), "ｦ");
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
    fn ascii_and_symbols() {
        assert_eq!(to_zengin_kana("ＡＢＣ　ｓｈｏｐ").unwrap(), "ABC SHOP");
        assert_eq!(to_zengin_kana("ｶ)ﾈﾛｷ ﾗﾎﾞ").unwrap(), "ｶ)ﾈﾛｷ ﾗﾎﾞ");
        assert_eq!(to_zengin_kana("（カ）サンプル").unwrap(), "(ｶ)ｻﾝﾌﾟﾙ");
        assert_eq!(to_zengin_kana("コーポ・ネロキ").unwrap(), "ｺ-ﾎﾟ.ﾈﾛｷ");
        assert_eq!(
            to_zengin_kana("「テスト」、１２３。").unwrap(),
            "｢ﾃｽﾄ｣,123."
        );
        assert_eq!(to_zengin_kana("￥").unwrap(), "\\");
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
        assert_eq!(to_zengin_kana_truncated("ガギグ", 3).unwrap(), "ｶﾞｷ");
        assert_eq!(to_zengin_kana_truncated("アイ", 30).unwrap(), "ｱｲ");
    }
}
