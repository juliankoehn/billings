use crate::error::{CoreError, Result};
use chrono::{Datelike, NaiveDate};

enum Token {
    Literal(String),
    Year4,
    Year2,
    Month,
    Seq(usize),
}

fn tokenize(pattern: &str) -> Result<Vec<Token>> {
    let invalid = |msg: &str| CoreError::invalid("numberFormat", msg);
    let mut tokens = Vec::new();
    let mut rest = pattern;
    while let Some(start) = rest.find('{') {
        if start > 0 {
            tokens.push(Token::Literal(rest[..start].to_string()));
        }
        let end = rest[start..]
            .find('}')
            .ok_or_else(|| invalid("„{“ ohne passendes „}“"))?
            + start;
        let name = &rest[start + 1..end];
        if name.contains('{') {
            return Err(invalid("„{“ ohne passendes „}“"));
        }
        tokens.push(match name {
            "YYYY" => Token::Year4,
            "YY" => Token::Year2,
            "MM" => Token::Month,
            n if !n.is_empty() && n.chars().all(|c| c == 'N') => Token::Seq(n.len()),
            other => return Err(invalid(&format!("unbekannter Platzhalter {{{other}}}"))),
        });
        rest = &rest[end + 1..];
    }
    if !rest.is_empty() {
        if rest.contains('}') {
            return Err(invalid("„}“ ohne passendes „{“"));
        }
        tokens.push(Token::Literal(rest.to_string()));
    }
    match tokens.iter().filter(|t| matches!(t, Token::Seq(_))).count() {
        1 => Ok(tokens),
        0 => Err(invalid("Laufnummer {NNNN} fehlt")),
        _ => Err(invalid("nur eine Laufnummer {N…} erlaubt")),
    }
}

pub fn validate_pattern(pattern: &str) -> Result<()> {
    tokenize(pattern).map(|_| ())
}

pub fn format_number(pattern: &str, seq: u32, date: NaiveDate) -> Result<String> {
    Ok(tokenize(pattern)?
        .into_iter()
        .map(|t| match t {
            Token::Literal(s) => s,
            Token::Year4 => format!("{:04}", date.year()),
            Token::Year2 => format!("{:02}", date.year() % 100),
            Token::Month => format!("{:02}", date.month()),
            Token::Seq(w) => format!("{seq:0w$}"),
        })
        .collect())
}
