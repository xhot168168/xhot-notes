//! 行尾写 `=` 时的心算：`机票 1280 + 酒店 460 × 2 =` 得 `2200`，文字忽略。

/// 括号和负号最多套几层，免得一长串括号把栈用完。
const MAX_DEPTH: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Token {
    Number(f64),
    Plus,
    Minus,
    Times,
    Divide,
    Open,
    Close,
    Percent,
}

/// `line` 以等号结尾、左边是看得懂的算式时，给出结果。
pub fn evaluate(line: &str) -> Option<String> {
    let line = line.trim_end();
    let left = line.strip_suffix(['=', '＝'])?;
    if left.ends_with(['=', '＝', '!', '<', '>']) {
        return None;
    }
    // 「共 = 3 + 4 =」只算最后一段。
    let left = left.rsplit(['=', '＝']).next()?;
    let (tokens, grouped) = tokenize(left)?;
    let mut parser = Parser {
        tokens: &tokens,
        at: 0,
        operations: 0,
    };
    let value = parser.sum(0)?.0;
    if parser.at < tokens.len() || parser.operations == 0 {
        return None;
    }
    format(value, grouped)
}

/// 拆成数和符号，并说明有没有用千分位逗号。
fn tokenize(text: &str) -> Option<(Vec<Token>, bool)> {
    let chars: Vec<char> = text.chars().collect();
    let digit = |i: usize| chars.get(i).is_some_and(char::is_ascii_digit);
    let letter = |i: usize| chars.get(i).is_some_and(|c| c.is_alphabetic());
    let mut tokens = Vec::new();
    let mut grouped = false;
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        if digit(at) || (c == '.' && digit(at + 1)) {
            if is_date(&chars[at..]) {
                return None;
            }
            let (value, length, commas) = number(&chars[at..])?;
            at += length;
            // 10:30 是时间。
            if matches!(chars.get(at), Some(':' | '：')) && digit(at + 1) {
                return None;
            }
            grouped |= commas;
            tokens.push(Token::Number(value));
            continue;
        }
        let between_letters = at > 0 && letter(at - 1) && letter(at + 1);
        let after_value = matches!(
            tokens.last(),
            Some(Token::Number(_) | Token::Close | Token::Percent)
        );
        let token = match c {
            'x' | 'X' if after_value && !letter(at + 1) => Some(Token::Times),
            _ if c.is_ascii_alphabetic() || c == '_' => {
                // XHot2 里的 2 是名字的一部分。
                while chars
                    .get(at)
                    .is_some_and(|c| c.is_ascii_alphanumeric() || *c == '_')
                {
                    at += 1;
                }
                continue;
            }
            // 加粗的符号。
            '*' if chars.get(at + 1) == Some(&'*') => {
                at += 2;
                continue;
            }
            '-' | '/' if between_letters => None,
            '+' | '＋' => Some(Token::Plus),
            '-' | '－' | '−' | '–' => Some(Token::Minus),
            '*' | '＊' | '×' => Some(Token::Times),
            '/' | '／' | '÷' => Some(Token::Divide),
            '(' | '（' => Some(Token::Open),
            ')' | '）' => Some(Token::Close),
            '%' | '％' => Some(Token::Percent),
            _ => None,
        };
        tokens.extend(token);
        at += 1;
    }
    Some((tokens, grouped))
}

/// 开头的数：值、占几个字、有没有千分位逗号。
fn number(chars: &[char]) -> Option<(f64, usize, bool)> {
    let digits = |from: usize| {
        chars[from.min(chars.len())..]
            .iter()
            .take_while(|c| c.is_ascii_digit())
            .count()
    };
    let mut at = digits(0);
    let mut text: String = chars[..at].iter().collect();
    let mut grouped = false;
    if (1..=3).contains(&at) {
        while chars.get(at) == Some(&',') && digits(at + 1) == 3 {
            text.extend(&chars[at + 1..at + 4]);
            at += 4;
            grouped = true;
        }
    }
    if chars.get(at) == Some(&'.') && digits(at + 1) > 0 {
        let end = at + 1 + digits(at + 1);
        text.extend(&chars[at..end]);
        at = end;
    }
    text.parse().ok().map(|value| (value, at, grouped))
}

/// 开头像不像日期或电话：2026-12-27、27/12/2026、12-07、010-1234。
fn is_date(chars: &[char]) -> bool {
    let run: String = chars
        .iter()
        .take_while(|c| c.is_ascii_digit() || matches!(c, '-' | '/'))
        .collect();
    let parts: Vec<&str> = run.trim_end_matches(['-', '/']).split(['-', '/']).collect();
    if parts.len() < 2 || parts.iter().any(|part| part.is_empty()) {
        return false;
    }
    let short = |part: &&str| part.len() <= 2;
    let long_number = parts.len() == 3 && parts.iter().map(|part| part.len()).sum::<usize>() >= 11;
    parts.iter().any(|p| p.len() > 1 && p.starts_with('0'))
        || long_number
        || matches!(parts[..], [y, ref rest @ ..] if rest.len() == 2 && y.len() == 4 && rest.iter().all(short))
        || matches!(parts[..], [ref rest @ .., y] if rest.len() == 2 && y.len() == 4 && rest.iter().all(short))
}

struct Parser<'a> {
    tokens: &'a [Token],
    at: usize,
    /// 做了几次加减乘除。只有一个数不算算式。
    operations: usize,
}

/// 值，以及它是不是单独一个百分数。
type Value = (f64, bool);

impl Parser<'_> {
    fn take(&mut self, wanted: &[Token]) -> Option<Token> {
        let token = *self.tokens.get(self.at)?;
        wanted.contains(&token).then(|| {
            self.at += 1;
            token
        })
    }

    fn sum(&mut self, depth: usize) -> Option<Value> {
        let mut left = self.product(depth)?;
        while let Some(operator) = self.take(&[Token::Plus, Token::Minus]) {
            let (value, percent) = self.product(depth)?;
            // 「200 + 10%」是涨一成，和计算器一致。
            let change = if percent && !left.1 {
                left.0 * value
            } else {
                value
            };
            let percent = percent && left.1;
            left = match operator {
                Token::Plus => (left.0 + change, percent),
                _ => (left.0 - change, percent),
            };
            self.operations += 1;
        }
        Some(left)
    }

    fn product(&mut self, depth: usize) -> Option<Value> {
        let mut left = self.factor(depth)?;
        while let Some(operator) = self.take(&[Token::Times, Token::Divide]) {
            let (right, _) = self.factor(depth)?;
            left = match operator {
                Token::Times => (left.0 * right, false),
                _ if right == 0. => return None,
                _ => (left.0 / right, false),
            };
            self.operations += 1;
        }
        Some(left)
    }

    fn factor(&mut self, depth: usize) -> Option<Value> {
        if depth > MAX_DEPTH {
            return None;
        }
        let token = *self.tokens.get(self.at)?;
        self.at += 1;
        let value = match token {
            Token::Minus => {
                let (value, percent) = self.factor(depth + 1)?;
                return Some((-value, percent));
            }
            Token::Number(value) => value,
            Token::Open => {
                let (value, _) = self.sum(depth + 1)?;
                self.take(&[Token::Close])?;
                value
            }
            _ => return None,
        };
        if self.take(&[Token::Percent]).is_some() {
            return Some((value / 100., true));
        }
        Some((value, false))
    }
}

fn format(value: f64, grouped: bool) -> Option<String> {
    if !value.is_finite() || value.abs() >= 1e15 {
        return None;
    }
    // 总共留约 12 位有效数字，盖住 0.1 + 0.2 这类误差。
    let whole = (value.abs().log10().floor().max(0.)) as usize + 1;
    let text = format!("{value:.*}", 12_usize.saturating_sub(whole).clamp(1, 10));
    let text = text.trim_end_matches('0').trim_end_matches('.');
    let text = if text == "-0" { "0" } else { text };
    if !grouped {
        return Some(text.to_owned());
    }
    let (sign, text) = text
        .strip_prefix('-')
        .map_or(("", text), |rest| ("-", rest));
    let (integer, fraction) = text.split_at(text.find('.').unwrap_or(text.len()));
    let mut out = String::from(sign);
    for (i, digit) in integer.chars().enumerate() {
        if i > 0 && (integer.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out.push_str(fraction);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::evaluate;

    #[track_caller]
    fn check(line: &str, expected: &str) {
        assert_eq!(evaluate(line).as_deref(), Some(expected), "{line}");
    }

    #[test]
    fn arithmetic() {
        check("1+1=", "2");
        check("机票 1280 + 酒店 460 × 2 =", "2200");
        check("(1 + 2) * 3 - 4 / 2 = ", "7");
        check("（1＋2）÷ 4＝", "0.75");
        check("-3 + 1 =", "-2");
        check("0.1 + 0.2 =", "0.3");
        check("10 / 3 =", "3.3333333333");
        check("3 x 4 =", "12");
        check("合计 = 3 + 4 =", "7");
        check("**共** 3 + 4 =", "7");
        check("2 - 2 =", "0");
        check("1000000 * 1000000 =", "1000000000000");
    }

    #[test]
    fn percent() {
        check("200 * 15% =", "30");
        check("200 + 10% =", "220");
        check("200 - 10% =", "180");
        check("5% + 5% =", "0.1");
    }

    #[test]
    fn thousands() {
        check("1,280 + 460 =", "1,740");
        check("1,234,567.5 - 0.25 =", "1,234,567.25");
        check("1,000 - 2,500 =", "-1,500");
        assert_eq!(evaluate("1,28 + 4 ="), None);
    }

    #[test]
    fn names_and_words_are_ignored() {
        check("XHot2 用了 3 天 + 4 天 =", "7");
        check("T-shirt 20 + 5 =", "25");
        check("2000/4=", "500");
        check("12/27*27=", "12");
    }

    #[test]
    fn not_a_calculation() {
        for line in [
            "",
            "=",
            "价格 =",
            "x = 5",
            "1280 =",
            "15% =",
            "1 / 0 =",
            "1 / (2 - 2) =",
            "3 4 + 5 =",
            "3 + =",
            "(3 + 4 =",
            "1 + 1 ==",
            "3 >=",
            "2026-12-27 =",
            "2026/12/27 =",
            "27/12/2026 =",
            "12-07 =",
            "10:30 - 9:00 =",
            "12月27日 + 3 =",
            "138-1234-5678 =",
            "010-12345678 =",
        ] {
            assert_eq!(evaluate(line), None, "{line}");
        }
    }

    #[test]
    fn deep_nesting_does_not_overflow() {
        let line = format!("{}1+1{}=", "(".repeat(100_000), ")".repeat(100_000));
        assert_eq!(evaluate(&line), None);
        assert_eq!(evaluate(&format!("{}1+1=", "-".repeat(100_000))), None);
    }
}
