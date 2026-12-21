//! Fabric-style version numbers and version predicates.
//!
//! Mods declare dependencies such as `"minecraft": "~1.21.1"` or `"fabricloader": ">=0.16.0"`.
//! [`Version`] compares the SemVer-like versions Fabric uses (`1.21.1`, `0.20.1`,
//! `0.116.19+1.21.1`: build metadata after `+` is ignored, pre-release after `-` sorts before the
//! release), and [`VersionPredicate`] parses the predicate syntax of Fabric's
//! `VersionPredicateParser`: space-separated conditions are combined with AND, `||` with OR,
//! wildcards (`1.21.x`, `*`), `~` (same minor line), `^` (same leftmost non-zero component) and
//! the comparison operators.

use std::cmp::Ordering;
use std::fmt;

/// A Fabric/SemVer-style version. Two versions are equal when their numbers and pre-release
/// identifiers are equal: `1.21` and `1.21.0` are the same version, build metadata is ignored.
#[derive(Clone, Debug)]
pub struct Version {
    raw: String,
    core: [u64; 3],
    pre: Vec<PreId>,
}

/// One dot-separated pre-release identifier: numeric ones sort numerically and before text.
#[derive(Clone, Debug, PartialEq, Eq)]
enum PreId {
    Num(u64),
    Text(String),
}

impl Version {
    /// Parses `raw`; leading and trailing whitespace is ignored.
    pub fn parse(raw: &str) -> Result<Self, String> {
        let text = raw.trim();
        if text.is_empty() {
            return Err("empty version".into());
        }
        if !text.starts_with(|c: char| c.is_ascii_digit()) {
            return Err(format!(
                "invalid version `{text}`: it must start with a number"
            ));
        }
        let without_build = text.split('+').next().unwrap_or(text);
        let (core_text, pre_text) = match without_build.split_once('-') {
            Some((core, pre)) => (core, Some(pre)),
            None => (without_build, None),
        };
        let mut core = [0u64; 3];
        let mut count = 0;
        for part in core_text.split('.') {
            if count == 3 {
                return Err(format!(
                    "invalid version `{text}`: more than three number components"
                ));
            }
            let number: u64 = part
                .parse()
                .map_err(|_| format!("invalid version `{text}`: `{part}` is not a number"))?;
            core[count] = number;
            count += 1;
        }
        if count == 0 {
            return Err(format!("invalid version `{text}`: no number components"));
        }
        let mut pre = Vec::new();
        if let Some(pre_ids) = pre_text {
            if pre_ids.is_empty() {
                return Err(format!("invalid version `{text}`: empty pre-release"));
            }
            for id in pre_ids.split('.') {
                if id.is_empty() {
                    return Err(format!(
                        "invalid version `{text}`: empty pre-release identifier"
                    ));
                }
                match id.parse::<u64>() {
                    Ok(n) => pre.push(PreId::Num(n)),
                    Err(_) => pre.push(PreId::Text(id.to_owned())),
                }
            }
        }
        Ok(Self {
            raw: text.to_owned(),
            core,
            pre,
        })
    }

    /// The version as written.
    pub fn raw(&self) -> &str {
        &self.raw
    }

    /// Whether this is a pre-release (`1.21.2-rc1`).
    pub fn is_prerelease(&self) -> bool {
        !self.pre.is_empty()
    }

    fn cmp_pre(&self, other: &Self) -> Ordering {
        match (self.pre.is_empty(), other.pre.is_empty()) {
            (true, true) => return Ordering::Equal,
            (true, false) => return Ordering::Greater,
            (false, true) => return Ordering::Less,
            (false, false) => {}
        }
        for (a, b) in self.pre.iter().zip(&other.pre) {
            let ord = match (a, b) {
                (PreId::Num(x), PreId::Num(y)) => x.cmp(y),
                (PreId::Num(_), PreId::Text(_)) => Ordering::Less,
                (PreId::Text(_), PreId::Num(_)) => Ordering::Greater,
                (PreId::Text(x), PreId::Text(y)) => x.cmp(y),
            };
            if ord != Ordering::Equal {
                return ord;
            }
        }
        self.pre.len().cmp(&other.pre.len())
    }
}

impl PartialEq for Version {
    fn eq(&self, other: &Self) -> bool {
        self.core == other.core && self.pre == other.pre
    }
}

impl Eq for Version {}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        self.core.cmp(&other.core).then_with(|| self.cmp_pre(other))
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.raw)
    }
}

/// A version predicate: alternatives (`||`) of AND-combined conditions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionPredicate {
    raw: String,
    alternatives: Vec<Vec<Condition>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Condition {
    op: Op,
    version: PartialVersion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Any,
    Equal,
    Greater,
    GreaterEq,
    Less,
    LessEq,
    Tilde,
    Caret,
}

/// A version with optional wildcard components (`1.21.x`) and an optional pre-release.
#[derive(Clone, Debug, PartialEq, Eq)]
struct PartialVersion {
    /// `None` is a wildcard component (`x`, `X`, `*`).
    parts: Vec<Option<u64>>,
    pre: Vec<PreId>,
}

impl PartialVersion {
    fn parse(text: &str) -> Result<Self, String> {
        let text = text.trim();
        if text.is_empty() {
            return Err("missing version".into());
        }
        let without_build = text.split('+').next().unwrap_or(text);
        let (core_text, pre_text) = match without_build.split_once('-') {
            Some((core, pre)) => (core, Some(pre)),
            None => (without_build, None),
        };
        let mut parts = Vec::new();
        let mut wildcard_seen = false;
        for raw in core_text.split('.') {
            if parts.len() == 3 {
                return Err(format!("`{text}`: more than three components"));
            }
            if matches!(raw, "x" | "X" | "*") {
                wildcard_seen = true;
                parts.push(None);
            } else if wildcard_seen {
                return Err(format!(
                    "`{text}`: a number cannot follow a wildcard component"
                ));
            } else {
                let n: u64 = raw
                    .parse()
                    .map_err(|_| format!("`{text}`: `{raw}` is not a number"))?;
                parts.push(Some(n));
            }
        }
        if parts.is_empty() {
            return Err(format!("`{text}`: no components"));
        }
        let mut pre = Vec::new();
        if let Some(pre_ids) = pre_text {
            if pre_ids.is_empty() {
                return Err(format!("`{text}`: empty pre-release"));
            }
            for id in pre_ids.split('.') {
                match id.parse::<u64>() {
                    Ok(n) => pre.push(PreId::Num(n)),
                    Err(_) if !id.is_empty() => pre.push(PreId::Text(id.to_owned())),
                    Err(_) => return Err(format!("`{text}`: empty pre-release identifier")),
                }
            }
        }
        Ok(Self { parts, pre })
    }

    fn has_wildcard(&self) -> bool {
        self.parts.iter().any(Option::is_none)
    }

    /// The version with missing components filled with 0.
    fn normalized(&self) -> Version {
        let mut core = [0u64; 3];
        for (i, part) in self.parts.iter().enumerate().take(3) {
            core[i] = part.unwrap_or(0);
        }
        let raw = format!(
            "{}.{}.{}{}",
            core[0],
            core[1],
            core[2],
            if self.pre.is_empty() {
                String::new()
            } else {
                format!(
                    "-{}",
                    self.pre
                        .iter()
                        .map(|p| match p {
                            PreId::Num(n) => n.to_string(),
                            PreId::Text(s) => s.clone(),
                        })
                        .collect::<Vec<_>>()
                        .join(".")
                )
            }
        );
        Version {
            raw,
            core,
            pre: self.pre.clone(),
        }
    }

    /// Whether `version` matches the specified leading components.
    fn prefix_matches(&self, version: &Version) -> bool {
        for (i, part) in self.parts.iter().enumerate() {
            let Some(wanted) = part else { break };
            if version.core[i] != *wanted {
                return false;
            }
        }
        true
    }

    /// The number of leading components that were written before a wildcard (or all of them).
    fn specified(&self) -> usize {
        self.parts.iter().take_while(|p| p.is_some()).count()
    }
}

impl VersionPredicate {
    /// Parses a Fabric version predicate such as `>=0.16.0`, `~1.21.1` or `>=1.0 <2.0`.
    pub fn parse(raw: &str) -> Result<Self, String> {
        let text = raw.trim();
        if text.is_empty() {
            return Err("empty version predicate".into());
        }
        let mut alternatives = Vec::new();
        for group in text.split("||") {
            let mut conditions = Vec::new();
            for token in group.split_whitespace() {
                conditions.push(Condition::parse(token)?);
            }
            if conditions.is_empty() {
                return Err(format!("`{text}`: empty alternative"));
            }
            alternatives.push(conditions);
        }
        Ok(Self {
            raw: text.to_owned(),
            alternatives,
        })
    }

    /// Whether `version` satisfies the predicate.
    pub fn matches(&self, version: &Version) -> bool {
        self.alternatives
            .iter()
            .any(|group| group.iter().all(|c| c.matches(version)))
    }

    /// The predicate as written.
    pub fn raw(&self) -> &str {
        &self.raw
    }
}

impl fmt::Display for VersionPredicate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.raw)
    }
}

impl Condition {
    fn parse(token: &str) -> Result<Self, String> {
        let token = token.trim();
        let (op, rest) = if let Some(rest) = token.strip_prefix(">=") {
            (Op::GreaterEq, rest)
        } else if let Some(rest) = token.strip_prefix("<=") {
            (Op::LessEq, rest)
        } else if let Some(rest) = token.strip_prefix('>') {
            (Op::Greater, rest)
        } else if let Some(rest) = token.strip_prefix('<') {
            (Op::Less, rest)
        } else if let Some(rest) = token.strip_prefix('=') {
            (Op::Equal, rest)
        } else if let Some(rest) = token.strip_prefix('~') {
            (Op::Tilde, rest)
        } else if let Some(rest) = token.strip_prefix('^') {
            (Op::Caret, rest)
        } else {
            (Op::Equal, token)
        };
        let rest = rest.trim();
        if rest.is_empty() {
            return Err(format!("`{token}`: missing version after the operator"));
        }
        if matches!(rest, "*" | "x" | "X") && matches!(op, Op::Equal | Op::Any) {
            return Ok(Self {
                op: Op::Any,
                version: PartialVersion {
                    parts: Vec::new(),
                    pre: Vec::new(),
                },
            });
        }
        let version = PartialVersion::parse(rest).map_err(|e| format!("`{token}`: {e}"))?;
        if version.has_wildcard() && !matches!(op, Op::Equal) {
            return Err(format!(
                "`{token}`: wildcards are only allowed without an operator"
            ));
        }
        Ok(Self { op, version })
    }

    fn matches(&self, version: &Version) -> bool {
        match self.op {
            Op::Any => true,
            Op::Equal if self.version.has_wildcard() => self.version.prefix_matches(version),
            Op::Equal => *version == self.version.normalized(),
            Op::Greater => *version > self.version.normalized(),
            Op::GreaterEq => *version >= self.version.normalized(),
            Op::Less => *version < self.version.normalized(),
            Op::LessEq => *version <= self.version.normalized(),
            Op::Tilde => {
                let lower = self.version.normalized();
                if *version < lower {
                    return false;
                }
                // `~1` allows every 1.x, `~1.2` and `~1.2.3` allow every 1.2.x.
                let upper = if self.version.specified() <= 1 {
                    Version {
                        raw: format!("{}.0.0", lower.core[0].saturating_add(1)),
                        core: [lower.core[0].saturating_add(1), 0, 0],
                        pre: Vec::new(),
                    }
                } else {
                    Version {
                        raw: format!("{}.{}.0", lower.core[0], lower.core[1].saturating_add(1)),
                        core: [lower.core[0], lower.core[1].saturating_add(1), 0],
                        pre: Vec::new(),
                    }
                };
                *version < upper
            }
            Op::Caret => {
                let lower = self.version.normalized();
                if *version < lower {
                    return false;
                }
                let [major, minor, patch] = lower.core;
                let upper = if major > 0 {
                    Version {
                        raw: format!("{}.0.0", major.saturating_add(1)),
                        core: [major.saturating_add(1), 0, 0],
                        pre: Vec::new(),
                    }
                } else if minor > 0 {
                    Version {
                        raw: format!("0.{}.0", minor.saturating_add(1)),
                        core: [0, minor.saturating_add(1), 0],
                        pre: Vec::new(),
                    }
                } else {
                    Version {
                        raw: format!("0.0.{}", patch.saturating_add(1)),
                        core: [0, 0, patch.saturating_add(1)],
                        pre: Vec::new(),
                    }
                };
                *version < upper
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(text: &str) -> Version {
        Version::parse(text).unwrap_or_else(|e| panic!("{text}: {e}"))
    }

    fn p(text: &str) -> VersionPredicate {
        VersionPredicate::parse(text).unwrap_or_else(|e| panic!("{text}: {e}"))
    }

    #[test]
    fn versions_order_like_semver() {
        assert!(v("1.21.1") > v("1.21"));
        assert_eq!(v("1.21.0"), v("1.21"));
        assert!(v("1.21.2") > v("1.21.1"));
        assert!(v("1.21.2-rc1") < v("1.21.2"));
        assert!(v("1.21.2-rc2") > v("1.21.2-rc1"));
        assert_eq!(v("0.116.19+1.21.1"), v("0.116.19"));
        assert!(Version::parse("").is_err());
        assert!(Version::parse("latest").is_err());
        assert!(Version::parse("1.2.3.4").is_err());
    }

    #[test]
    fn predicates_match_fabric_examples() {
        let minecraft = v("1.21.1");
        assert!(p("~1.21.1").matches(&minecraft));
        assert!(p("~1.21").matches(&minecraft));
        assert!(!p("~1.21.2").matches(&minecraft));
        assert!(p("1.21.x").matches(&minecraft));
        assert!(p("1.21.x").matches(&v("1.21.8")));
        assert!(!p("1.21.x").matches(&v("1.22.0")));
        assert!(p(">=1.21 <1.22").matches(&minecraft));
        assert!(p(">=1.21 <=1.21.1").matches(&minecraft));
        assert!(!p(">1.21.1").matches(&minecraft));
        assert!(p("*").matches(&minecraft));
        assert!(p("1.21.1 || 1.20.1").matches(&minecraft));
        assert!(!p("1.20.1 || 26.4").matches(&minecraft));
        assert!(p("=1.21.1").matches(&minecraft));
        assert!(!p("=1.21").matches(&minecraft));
        assert!(!p("^0.100.0").matches(&v("0.116.19+1.21.1")));
        assert!(p("^0.100.0").matches(&v("0.100.7")));
        assert!(p("^1.2.3").matches(&v("1.9.0")));
        assert!(!p("^1.2.3").matches(&v("2.0.0")));
        assert!(p("^0.2.3").matches(&v("0.2.9")));
        assert!(!p("^0.2.3").matches(&v("0.3.0")));
        assert!(!p("^0.100.0").matches(&v("0.99.5")));
        assert!(p(">=0.16.0").matches(&v("0.20.1")));
        assert!(p(">=21").matches(&v("21")));
        assert!(p(">=21").matches(&v("25.0.4")));
        assert!(!p("<=21").matches(&v("21.0.1")));
    }

    #[test]
    fn invalid_predicates_are_rejected() {
        assert!(VersionPredicate::parse("~1.21.x").is_err());
        assert!(VersionPredicate::parse("").is_err());
        assert!(VersionPredicate::parse(">=").is_err());
        assert!(VersionPredicate::parse("one").is_err());
        assert!(VersionPredicate::parse("1.2.x.4").is_err());
    }
}
