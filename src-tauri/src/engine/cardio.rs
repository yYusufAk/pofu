//! Kart içe/dışa aktarma ayrıştırıcıları (saf fonksiyonlar).

use crate::domain::{Card, CardKind, NewCard};
use crate::error::{AppError, AppResult};

const HEADER_WORDS: [&str; 8] = [
    "front", "ön", "on", "question", "soru", "term", "kelime", "word",
];

fn new_card(front: &str, back: Option<&str>) -> Option<NewCard> {
    let front = front.trim();
    if front.is_empty() {
        return None;
    }
    let back = back.map(str::trim).filter(|b| !b.is_empty());
    Some(NewCard {
        kind: if back.is_some() {
            CardKind::Qa
        } else {
            CardKind::Exposure
        },
        front: front.to_string(),
        back: back.map(str::to_string),
        reverse: false,
        deck: None,
    })
}

/// CSV: `ön,arka` (arka boşsa hatırlatma kartı). Başlık satırı otomatik atlanır.
/// Virgül yoksa ve noktalı virgül varsa (Türkçe Excel) ayraç `;` kabul edilir.
pub fn parse_csv(text: &str) -> AppResult<Vec<NewCard>> {
    let first = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let delimiter = if !first.contains(',') && first.contains(';') {
        b';'
    } else {
        b','
    };
    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .delimiter(delimiter)
        .from_reader(text.as_bytes());
    let mut out = Vec::new();
    for (i, rec) in rdr.records().enumerate() {
        let rec = rec.map_err(|e| AppError::Validation(format!("csv: {e}")))?;
        let front = rec.get(0).unwrap_or("");
        if i == 0 && HEADER_WORDS.contains(&front.trim().to_lowercase().as_str()) {
            continue;
        }
        if let Some(c) = new_card(front, rec.get(1)) {
            out.push(c);
        }
    }
    Ok(out)
}

/// HTML etiketlerini ve sık kullanılan varlıkları temizler (Anki dışa aktarımları HTML içerebilir).
fn strip_html(s: &str) -> String {
    let s = s
        .replace("<br>", " ")
        .replace("<br/>", " ")
        .replace("<br />", " ")
        .replace("<div>", " ");
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    let out = out
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&");
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Anki "Notes in Plain Text": tab ayraçlı; `#` ile başlayan satırlar ayardır, atlanır.
pub fn parse_anki_txt(text: &str) -> Vec<NewCard> {
    text.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| {
            let mut parts = l.split('\t');
            let front = strip_html(parts.next().unwrap_or(""));
            let back = parts.next().map(strip_html);
            new_card(&front, back.as_deref())
        })
        .collect()
}

/// Kartları `front,back` başlıklı CSV olarak yazar.
pub fn export_csv(cards: &[Card]) -> AppResult<String> {
    let mut w = csv::Writer::from_writer(vec![]);
    let err = |e: csv::Error| AppError::Other(e.to_string());
    w.write_record(["front", "back"]).map_err(err)?;
    for c in cards {
        w.write_record([c.front.as_str(), c.back.as_deref().unwrap_or("")])
            .map_err(err)?;
    }
    let bytes = w.into_inner().map_err(|e| AppError::Other(e.to_string()))?;
    String::from_utf8(bytes).map_err(|e| AppError::Other(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Card, CardKind, NewCard};
    use crate::engine::fsrs::CardState;

    fn qa(f: &str, b: &str) -> NewCard {
        NewCard {
            kind: CardKind::Qa,
            front: f.into(),
            back: Some(b.into()),
            reverse: false,
            deck: None,
        }
    }

    #[test]
    fn csv_with_and_without_header() {
        let with = parse_csv("front,back\napple,elma\nbook,kitap\n").unwrap();
        assert_eq!(with, vec![qa("apple", "elma"), qa("book", "kitap")]);
        let without = parse_csv("apple,elma\n\nnote only\n").unwrap();
        assert_eq!(without[0], qa("apple", "elma"));
        assert_eq!(
            without[1],
            NewCard {
                kind: CardKind::Exposure,
                front: "note only".into(),
                back: None,
                reverse: false,
                deck: None,
            }
        );
        assert_eq!(without.len(), 2);
        assert_eq!(parse_csv("ön,arka\nx,y").unwrap(), vec![qa("x", "y")]);
    }

    #[test]
    fn csv_quoted_commas_and_semicolons() {
        let v = parse_csv("\"hello, world\",\"merhaba, dünya\"\n").unwrap();
        assert_eq!(v, vec![qa("hello, world", "merhaba, dünya")]);
        let semi = parse_csv("apple;elma\nbook;kitap").unwrap();
        assert_eq!(semi, vec![qa("apple", "elma"), qa("book", "kitap")]);
    }

    #[test]
    fn anki_txt_strips_html_and_comments() {
        let txt = "#separator:tab\n#html:true\napple<br>pie\t<b>elma</b>&nbsp;tatlısı\nsolo line\n\nfish &amp; chips\tbalık &lt;ve&gt; patates\n";
        let v = parse_anki_txt(txt);
        assert_eq!(v[0], qa("apple pie", "elma tatlısı"));
        assert_eq!(v[1].kind, CardKind::Exposure);
        assert_eq!(v[2], qa("fish & chips", "balık <ve> patates"));
        assert_eq!(v.len(), 3);
    }

    #[test]
    fn export_roundtrip() {
        let card = |f: &str, b: Option<&str>| Card {
            id: "x".into(),
            kind: if b.is_some() {
                CardKind::Qa
            } else {
                CardKind::Exposure
            },
            front: f.into(),
            back: b.map(Into::into),
            pair_id: None,
            deck: "Genel".into(),
            state: CardState::New,
            stability: None,
            difficulty: None,
            due_at: None,
            last_review_at: None,
            reps: 0,
            lapses: 0,
            created_at: 0,
            updated_at: 0,
        };
        let out = export_csv(&[card("a, b", Some("c \"d\"")), card("only", None)]).unwrap();
        assert!(out.starts_with("front,back\n"));
        let back = parse_csv(&out).unwrap();
        assert_eq!(back[0], qa("a, b", "c \"d\""));
        assert_eq!(back[1].kind, CardKind::Exposure);
    }
}
