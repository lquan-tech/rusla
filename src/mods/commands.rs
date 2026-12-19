//! Native commands produce reviewable results. They never evaluate user code.
use super::{Builtin, Profile};

const NATIVE: [&str; 3] = ["avatar", "math", "chia"];

pub(super) fn reserved(name: &str) -> bool {
    NATIVE.contains(&name)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Command<'a> {
    Avatar(&'a str),
    Math(&'a str),
    SplitBill(&'a str),
    Template(&'a str),
    Script { id: &'a str, args: &'a str },
}

impl Profile {
    pub fn command_names(&self, safe_mode: bool) -> impl Iterator<Item = &str> {
        self.on(Builtin::QuickCommands)
            .then_some(&self.commands)
            .into_iter()
            .flat_map(move |templates| {
                NATIVE
                    .into_iter()
                    .filter(move |name| {
                        !templates.contains_key(*name)
                            && !self.enabled_scripts(safe_mode).any(|p| p.command == *name)
                    })
                    .chain(templates.keys().map(String::as_str))
            })
            .chain(
                self.enabled_scripts(safe_mode)
                    .map(|p| p.command.as_str())
                    .filter(|s| !s.is_empty()),
            )
    }

    pub fn command<'a>(&'a self, text: &'a str, safe_mode: bool) -> Option<Command<'a>> {
        let text = text.trim().strip_prefix('/')?;
        let (name, rest) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
        if name.is_empty() {
            return None;
        }
        let args = rest.trim();
        let quick = self.on(Builtin::QuickCommands);
        // Previously installed commands keep their exact behavior after the upgrade.
        if quick && args.is_empty() {
            if let Some(template) = self.commands.get(name) {
                return Some(Command::Template(template));
            }
        }
        if let Some(p) = self.enabled_scripts(safe_mode).find(|p| p.command == name) {
            return Some(Command::Script { id: &p.id, args });
        }
        if !quick {
            return None;
        }
        match name {
            "avatar" => Some(Command::Avatar(args)),
            "math" => Some(Command::Math(args)),
            "chia" => Some(Command::SplitBill(args)),
            _ => None,
        }
    }
}

const SYNTAX: &str = "Kiểm tra phép tính. Ví dụ: /math (120 + 30) × 15%";
const RANGE: &str = "Kết quả vượt giới hạn hoặc phép tính không xác định.";

struct Expression<'a>(&'a str);

impl Expression<'_> {
    fn peek(&mut self) -> Option<u8> {
        self.0 = self.0.trim_start();
        self.0.as_bytes().first().copied()
    }

    fn number(&mut self) -> Result<f64, &'static str> {
        let end = self
            .0
            .bytes()
            .take_while(|c| c.is_ascii_digit() || *c == b'.')
            .count();
        let value = self.0[..end].parse::<f64>().map_err(|_| SYNTAX)?;
        if !value.is_finite() {
            return Err(RANGE);
        }
        self.0 = &self.0[end..];
        Ok(value)
    }

    // Exponentiation associates right and binds more tightly than unary minus.
    fn parse(&mut self, min: u8, depth: u8) -> Result<f64, &'static str> {
        if depth > 32 {
            return Err("Phép tính lồng quá nhiều cấp.");
        }
        let first = self.peek().ok_or(SYNTAX)?;
        let mut lhs = match first {
            b'(' => {
                self.0 = &self.0[1..];
                let value = self.parse(0, depth + 1)?;
                self.0 = self.0.trim_start().strip_prefix(')').ok_or(SYNTAX)?;
                value
            }
            b'+' | b'-' => {
                self.0 = &self.0[1..];
                let value = self.parse(5, depth + 1)?;
                if first == b'-' {
                    -value
                } else {
                    value
                }
            }
            b'0'..=b'9' | b'.' => self.number()?,
            _ => return Err(SYNTAX),
        };
        if self.peek() == Some(b'%') {
            self.0 = &self.0[1..];
            lhs /= 100.0;
        }
        while let Some(op) = self.peek() {
            let (left, right) = match op {
                b'+' | b'-' => (1, 2),
                b'*' | b'/' => (3, 4),
                b'^' => (6, 5),
                _ => break,
            };
            if left < min {
                break;
            }
            self.0 = &self.0[1..];
            let rhs = self.parse(right, depth + 1)?;
            lhs = match op {
                b'+' => lhs + rhs,
                b'-' => lhs - rhs,
                b'*' => lhs * rhs,
                b'/' if rhs == 0.0 => return Err("Không thể chia cho 0."),
                b'/' => lhs / rhs,
                _ => lhs.powf(rhs),
            };
            if !lhs.is_finite() {
                return Err(RANGE);
            }
        }
        Ok(lhs)
    }
}

pub fn calculate(input: &str) -> Result<String, &'static str> {
    if input.len() > 512 {
        return Err("Phép tính tối đa 512 byte.");
    }
    let normalized = input
        .replace('×', "*")
        .replace('÷', "/")
        .replace('−', "-")
        .replace(',', ".");
    let mut expr = Expression(&normalized);
    let value = expr.parse(0, 0)?;
    if !expr.0.trim().is_empty() {
        return Err(SYNTAX);
    }
    if value == 0.0 {
        return Ok("0".into());
    }
    // Remove floating-point noise without rounding tiny nonzero results to zero.
    if value.fract() == 0.0 && value.abs() < 1e16 {
        return Ok(value.to_string());
    }
    let rounded = format!("{value:.14e}");
    if !(1e-9..1e16).contains(&value.abs()) {
        return Ok(rounded);
    }
    rounded
        .parse::<f64>()
        .map(|n| n.to_string())
        .map_err(|_| RANGE)
}

pub fn split_bill(input: &str) -> Result<String, &'static str> {
    const USAGE: &str = "Nhập tổng tiền (đồng) và số người. Ví dụ: /chia 350000 3";
    let mut fields = input.split_whitespace();
    let mut positive = || {
        fields
            .next()
            .and_then(|s| s.parse::<u64>().ok())
            .filter(|n| *n > 0)
            .ok_or(USAGE)
    };
    let total = positive()?;
    let people = positive()?;
    if fields.next().is_some() || people > total {
        return Err(USAGE);
    }
    let share = total / people;
    let extra = total % people;
    let money = |n: u64| {
        let mut digits = n.to_string();
        for i in (1..digits.len()).rev().skip(2).step_by(3) {
            digits.insert(i, '.');
        }
        format!("{digits} đ")
    };
    let detail = if extra == 0 {
        format!("mỗi người {}", money(share))
    } else {
        format!(
            "{extra} người {}, {} người {}",
            money(share + 1),
            people - extra,
            money(share)
        )
    };
    Ok(format!("{} chia {people} người: {detail}.", money(total)))
}
