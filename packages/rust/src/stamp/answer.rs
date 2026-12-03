//! An answer checked against its block, and the payload it stamps.

use std::collections::{BTreeMap, HashSet};

use super::{Answer, Child, Offered, Pairs, Refusal, STAMP_MASK, Stamp, StampOptions};
use crate::model::{Block, Kind};
use crate::row::{Dial, Field, FieldType, OptionRow};

/// What a kind of answer writes: the payload attributes, the children, and
/// the default sentence.
struct Made {
    attrs: Pairs,
    children: Vec<Child>,
    body: String,
}

impl Block {
    /// The stamp for `answer`, or why this block refuses it (§6).
    ///
    /// The answer is checked against the block as untrusted input, and the
    /// `default=` verdict (§4.1.3) is derived here, never taken from a client.
    ///
    /// ```
    /// use anvil_md::{Answer, Fence, StampOptions, parse};
    ///
    /// let doc = parse("@choice id=env\n? Deploy where?\n- prod | Production\n- stage | Staging", Fence::Complete);
    /// let stamp = doc.blocks[0].stamp(&Answer::Pick(vec!["stage".to_owned()]), &StampOptions::new().at("2026-11-12T14:02:00Z"))?;
    /// assert_eq!(
    ///     stamp.to_xml(),
    ///     "<stamp block=\"env\" kind=\"choice\" value=\"stage\" label=\"Staging\" at=\"2026-11-12T14:02:00Z\">\nI picked Staging.\n</stamp>",
    /// );
    /// # Ok::<(), anvil_md::Refusal>(())
    /// ```
    ///
    /// # Errors
    ///
    /// A [`Refusal`] when the block has no id, the answer is not the block's
    /// kind of answer, or it holds a value the block could not have produced.
    pub fn stamp(&self, answer: &Answer, options: &StampOptions) -> Result<Stamp, Refusal> {
        let id = self.id.as_ref().ok_or(Refusal::NoId)?;
        let made = match answer {
            Answer::Pick(values) => self.pick(values, options.offered.as_ref())?,
            Answer::Input(fields) => self.input(fields)?,
            Answer::Scale(notches) => self.scale(notches)?,
        };
        let mut attrs = made.attrs;
        for (key, value) in [("at", &options.at), ("by", &options.by)] {
            if let Some(value) = value.as_ref().filter(|v| !v.is_empty()) {
                attrs.push((key, value.clone()));
            }
        }
        Ok(Stamp {
            block: id.as_str().to_owned(),
            kind: self.kind,
            attrs,
            children: made.children,
            body: options.body.clone().unwrap_or(made.body),
        })
    }

    fn pick(&self, values: &[String], offered: Option<&Offered>) -> Result<Made, Refusal> {
        let rows = offered.map_or(self.options.as_slice(), |o| o.rows.as_slice());
        let picked = self.picked(values, rows)?;
        let labels: Vec<&str> = picked.iter().map(|r| r.label.as_str()).collect();
        let values: Vec<&str> = picked.iter().map(|r| r.value.as_str()).collect();
        let mut attrs: Pairs = if self.is_multi() {
            vec![("values", values.join(",")), ("labels", labels.join(","))]
        } else {
            vec![("value", values.join(",")), ("label", labels.join(","))]
        };
        // Only the defaults the human was SHOWN count: a live block whose rows
        // did not hold a defaulted value arrived with nothing checked.
        let preset: Vec<&str> = self
            .defaulted()
            .into_iter()
            .filter(|v| rows.iter().any(|r| r.value == *v))
            .collect();
        let verdict = (!preset.is_empty()).then(|| verdict(&preset, &values));
        if let Some(verdict) = verdict {
            attrs.push(("default", verdict.to_owned()));
        }
        let mut children = Vec::new();
        if let Some(offered) = offered {
            attrs.push(("query", offered.function.clone()));
            children.extend(offered.rows.iter().map(offered_child));
        }
        // The sentence must not say "I picked" over an answer the human only
        // accepted: that is the record claiming a choice nobody made.
        let body = if verdict == Some(ACCEPTED) {
            format!("I kept the defaults: {}.", list(&labels))
        } else {
            format!("I picked {}.", list(&labels))
        };
        Ok(Made {
            attrs,
            children,
            body,
        })
    }

    /// The rows picked, in row order rather than click order so the same
    /// answer is the same stamp; or why the pick could not have happened.
    fn picked<'r>(
        &self,
        values: &[String],
        rows: &'r [OptionRow],
    ) -> Result<Vec<&'r OptionRow>, Refusal> {
        if !matches!(self.kind, Kind::Choice | Kind::Gallery) {
            return Err(Refusal::NoRows { kind: self.kind });
        }
        let chosen: HashSet<&str> = values.iter().map(String::as_str).collect();
        if chosen.len() != values.len() {
            return Err(Refusal::PickedTwice);
        }
        if let Some(value) = values.iter().find(|v| !rows.iter().any(|r| &r.value == *v)) {
            return Err(Refusal::NotOffered {
                value: value.clone(),
            });
        }
        let picked: Vec<&OptionRow> = rows
            .iter()
            .filter(|r| chosen.contains(r.value.as_str()))
            .collect();
        if !self.is_multi() {
            return if picked.len() == 1 {
                Ok(picked)
            } else {
                Err(Refusal::NotOne)
            };
        }
        let count = picked.len() as f64;
        let min = self.attr_number("min", 1.0);
        let max = self.attr_number("max", rows.len() as f64);
        if count < min {
            Err(Refusal::TooFew { min })
        } else if count > max {
            Err(Refusal::TooMany { max })
        } else {
            Ok(picked)
        }
    }

    fn input(&self, fields: &BTreeMap<String, String>) -> Result<Made, Refusal> {
        if self.kind != Kind::Input {
            return Err(Refusal::NoFields { kind: self.kind });
        }
        if let Some(stray) = fields
            .keys()
            .find(|name| !self.fields.iter().any(|f| &f.name == *name))
        {
            return Err(Refusal::NotAField {
                name: stray.clone(),
            });
        }
        let preset = self.preset_switches();
        let mut children = Vec::new();
        let mut on = Vec::new();
        for field in &self.fields {
            let value = match fields.get(&field.name) {
                Some(value) => value.as_str(),
                // A pre-set switch left out keeps its default, as a dial left
                // alone keeps its notch: the client did not move it.
                None if preset.contains(&field.name.as_str()) => "true",
                None => "",
            };
            field.check(value).map_err(|source| Refusal::Field {
                name: field.name.clone(),
                source,
            })?;
            if field.kind == FieldType::Bool && value == "true" {
                on.push(field.name.as_str());
            }
            // Block order, and an empty field is not part of the answer.
            if !value.is_empty() {
                children.push(field_child(field, value));
            }
        }
        // Switches are all default= can set, so they are all that is compared:
        // typing a name is never "changing a default".
        let attrs = if preset.is_empty() {
            Vec::new()
        } else {
            vec![("default", verdict(&preset, &on).to_owned())]
        };
        Ok(Made {
            attrs,
            children,
            body: "I filled it in.".to_owned(),
        })
    }

    /// The switches `default=` turns on, each name once, as the reference's
    /// Set holds them: two fields sharing a name are two switches in `on`, so
    /// they compare as changed.
    fn preset_switches(&self) -> Vec<&str> {
        let mut preset = self.defaulted();
        let mut seen = HashSet::new();
        preset.retain(|name| seen.insert(*name));
        preset
    }

    fn scale(&self, notches: &BTreeMap<String, i64>) -> Result<Made, Refusal> {
        if self.kind != Kind::Scale {
            return Err(Refusal::NoDials { kind: self.kind });
        }
        if let Some(stray) = notches
            .keys()
            .find(|name| !self.dials.iter().any(|d| &d.name == *name))
        {
            return Err(Refusal::NotADial {
                name: stray.clone(),
            });
        }
        let steps = self.steps();
        let mut children = Vec::new();
        let mut said = Vec::new();
        for dial in &self.dials {
            let notch = notches
                .get(&dial.name)
                .copied()
                .unwrap_or(i64::from(dial.value));
            let Some(n) = u32::try_from(notch)
                .ok()
                .filter(|n| (1..=steps).contains(n))
            else {
                return Err(Refusal::Notch {
                    name: dial.name.clone(),
                    notch,
                    steps,
                });
            };
            children.push(dial_child(dial, n, steps));
            said.push(format!("{} to {n} of {steps}", dial.name));
        }
        Ok(Made {
            attrs: vec![("steps", steps.to_string())],
            children,
            body: format!("I set {}.", list(&said)),
        })
    }
}

const ACCEPTED: &str = "accepted";

/// `accepted` when the human submitted exactly what arrived checked, `changed`
/// otherwise (§4.1.3). Derived from the answer and the block, so no renderer
/// can claim the human accepted something they edited.
fn verdict(preset: &[&str], submitted: &[&str]) -> &'static str {
    let same = preset.len() == submitted.len() && preset.iter().all(|v| submitted.contains(v));
    if same { ACCEPTED } else { "changed" }
}

/// What a row looked like when offered, beyond its words, in a fixed order.
fn offered_child(row: &OptionRow) -> Child {
    let mut attrs: Pairs = vec![("value", row.value.clone()), ("label", row.label.clone())];
    let swatch = row.swatch.join(",");
    let faces = [
        ("hint", row.hint.as_deref()),
        ("img", row.img.as_deref()),
        ("swatch", Some(swatch.as_str())),
        ("font", row.font.as_deref()),
        ("sample", row.sample.as_deref()),
        ("alt", row.alt.as_deref()),
    ];
    for (key, value) in faces {
        if let Some(value) = value.filter(|v| !v.is_empty()) {
            attrs.push((key, value.to_owned()));
        }
    }
    if row.danger {
        attrs.push(("danger", "true".to_owned()));
    }
    Child {
        name: "offered",
        attrs,
        text: None,
    }
}

/// One field's value; a secret is masked here, never by the caller (§7.6).
fn field_child(field: &Field, value: &str) -> Child {
    let text = if field.kind == FieldType::Secret {
        STAMP_MASK
    } else {
        value
    };
    Child {
        name: "field",
        attrs: vec![("name", field.name.clone())],
        text: Some(text.to_owned()),
    }
}

fn dial_child(dial: &Dial, notch: u32, steps: u32) -> Child {
    Child {
        name: "dial",
        attrs: vec![
            ("name", dial.name.clone()),
            ("value", notch.to_string()),
            ("norm", norm(notch, steps)),
            ("poles", format!("{}|{}", dial.left, dial.right)),
        ],
        text: None,
    }
}

/// The notch as `0..1`, two places at most, no trailing zeros: `0.25`, `0.5`,
/// `1`. JavaScript's `toFixed(2)` rounds the double half up; on a track of 2
/// to 11 notches `(notch-1)/(steps-1)` lands on a half only when the divisor
/// is 8, where the double is exact, so integer rounding gives the same digits.
fn norm(notch: u32, steps: u32) -> String {
    let span = steps.saturating_sub(1).max(1);
    let k = notch.saturating_sub(1).min(span);
    let hundredths = (200 * k + span) / (2 * span);
    match hundredths {
        100 => "1".to_owned(),
        0 => "0".to_owned(),
        h if h % 10 == 0 => format!("0.{}", h / 10),
        h => format!("0.{h:02}"),
    }
}

/// `a`, `a and b`, `a, b and c`; `nothing` for none.
fn list<S: AsRef<str>>(items: &[S]) -> String {
    match items {
        [] => "nothing".to_owned(),
        [one] => one.as_ref().to_owned(),
        [head @ .., last] => {
            let head: Vec<&str> = head.iter().map(AsRef::as_ref).collect();
            format!("{} and {}", head.join(", "), last.as_ref())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn norm_prints_two_places_at_most() {
        assert_eq!(norm(2, 5), "0.25");
        assert_eq!(norm(3, 5), "0.5");
        assert_eq!(norm(5, 5), "1");
        assert_eq!(norm(1, 5), "0");
        assert_eq!(norm(2, 4), "0.33");
        assert_eq!(norm(3, 4), "0.67");
        assert_eq!(norm(2, 9), "0.13");
        assert_eq!(norm(2, 11), "0.1");
        assert_eq!(norm(2, 8), "0.14");
    }

    #[test]
    fn lists_read_as_a_sentence() {
        assert_eq!(list::<&str>(&[]), "nothing");
        assert_eq!(list(&["a"]), "a");
        assert_eq!(list(&["a", "b", "c"]), "a, b and c");
    }
}
