//! An answer checked against its block, and the payload it stamps.

use std::collections::{BTreeMap, HashSet};

use super::child::{ACCEPTED, dial_child, field_child, list, offered_child, verdict};
use super::{Answer, Child, Offered, Pairs, Refusal, Stamp, StampOptions};
use crate::first::first_of_each;
use crate::model::{Block, Kind, count};
use crate::row::{Field, FieldType, OptionRow, pickable_value};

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
    /// A [`Refusal`] when the block came from a still-streaming fence, has no
    /// id, the answer is not the block's kind of answer, it holds a value the
    /// block could not have produced (a value holding a `,` among them, which
    /// no stamp can carry), or the options offer rows from a function the
    /// block's `query=` does not call. [`Refusal::code`] is the stable reason.
    pub fn stamp(&self, answer: &Answer, options: &StampOptions) -> Result<Stamp, Refusal> {
        if self.is_streaming() {
            return Err(Refusal::Streaming);
        }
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
        if !self.kind.picks() {
            return Err(Refusal::NoRows { kind: self.kind });
        }
        self.check_offered(offered)?;
        // One row per value, the first winning, as the parse holds written
        // rows to: offered rows come from the host and are untrusted (§8.1),
        // and two rows answering to `a` stamped values="a,a".
        let rows = offered.map_or(self.options.as_slice(), |o| o.rows.as_slice());
        let rows = first_of_each(rows, |r| &r.value);
        let shown: HashSet<&str> = rows.iter().map(|r| r.value.as_str()).collect();
        let picked = self.picked(values, &rows, &shown)?;
        let labels: Vec<&str> = picked.iter().map(|r| r.label.as_str()).collect();
        let values: Vec<&str> = picked.iter().map(|r| r.value.as_str()).collect();
        let keys = if self.is_multi() {
            ("values", "labels")
        } else {
            ("value", "label")
        };
        let mut attrs: Pairs = vec![(keys.0, values.join(",")), (keys.1, labels.join(","))];
        let verdict = self.pick_verdict(&shown, &values);
        if let Some(verdict) = verdict {
            attrs.push(("default", verdict.to_owned()));
        }
        let mut children = Vec::new();
        if let Some(offered) = offered {
            attrs.push(("query", offered.function.clone()));
            children.extend(rows.iter().copied().map(offered_child));
        }
        Ok(Made {
            attrs,
            children,
            body: pick_sentence(verdict, &labels),
        })
    }

    /// The stamp records `query=` as offered rows' source, so only the
    /// function the agent asked for can have offered them.
    fn check_offered(&self, offered: Option<&Offered>) -> Result<(), Refusal> {
        match offered {
            Some(offered)
                if self
                    .live_source()
                    .is_none_or(|source| source.function != offered.function) =>
            {
                Err(Refusal::NotQueried {
                    function: offered.function.clone(),
                })
            }
            _ => Ok(()),
        }
    }

    /// The pick's `default=` verdict; `None` when nothing arrived checked.
    /// Only the defaults the human was SHOWN count: a live block whose rows
    /// did not hold a defaulted value arrived with nothing checked.
    fn pick_verdict(&self, shown: &HashSet<&str>, values: &[&str]) -> Option<&'static str> {
        let preset: HashSet<&str> = self
            .defaulted()
            .into_iter()
            .filter(|v| shown.contains(v))
            .collect();
        (!preset.is_empty()).then(|| verdict(&preset, values))
    }

    /// The rows picked, in row order rather than click order so the same
    /// answer is the same stamp; or why the pick could not have happened.
    fn picked<'r>(
        &self,
        values: &[String],
        rows: &[&'r OptionRow],
        shown: &HashSet<&str>,
    ) -> Result<Vec<&'r OptionRow>, Refusal> {
        let chosen: HashSet<&str> = values.iter().map(String::as_str).collect();
        if chosen.len() != values.len() {
            return Err(Refusal::PickedTwice);
        }
        // §4.1: a value holding a comma is offered for nothing, even by a
        // host whose rows hold one: values="a,b" for one row reads as two.
        let unknown = values
            .iter()
            .find(|v| !pickable_value(v) || !shown.contains(v.as_str()));
        if let Some(value) = unknown {
            return Err(Refusal::NotOffered {
                value: value.clone(),
            });
        }
        let picked: Vec<&OptionRow> = rows
            .iter()
            .copied()
            .filter(|r| chosen.contains(r.value.as_str()))
            .collect();
        if !self.is_multi() {
            return if picked.len() == 1 {
                Ok(picked)
            } else {
                Err(Refusal::NotOne)
            };
        }
        let count = count(picked.len());
        let (min, max) = self.pick_range(rows.len());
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
        if let Some(stray) = stray(fields, self.fields.iter().map(|f| f.name.as_str())) {
            return Err(Refusal::NotAField { name: stray });
        }
        let preset: HashSet<&str> = self.defaulted().into_iter().collect();
        let mut children = Vec::new();
        let mut on = Vec::new();
        for field in &self.fields {
            let value = filled(field, fields, &preset);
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

    fn scale(&self, notches: &BTreeMap<String, i64>) -> Result<Made, Refusal> {
        if self.kind != Kind::Scale {
            return Err(Refusal::NoDials { kind: self.kind });
        }
        if let Some(stray) = stray(notches, self.dials.iter().map(|d| d.name.as_str())) {
            return Err(Refusal::NotADial { name: stray });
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

/// The first name an answer gives that is none of `names`.
fn stray<'n, V>(
    given: &BTreeMap<String, V>,
    names: impl Iterator<Item = &'n str>,
) -> Option<String> {
    let names: HashSet<&str> = names.collect();
    given
        .keys()
        .find(|name| !names.contains(name.as_str()))
        .cloned()
}

/// The value a field stamps: the one given; else, for a pre-set switch left
/// out, `true`, as a dial left alone keeps its notch (the client did not move
/// it); else nothing.
fn filled<'v>(
    field: &Field,
    given: &'v BTreeMap<String, String>,
    preset: &HashSet<&str>,
) -> &'v str {
    match given.get(&field.name) {
        Some(value) => value,
        None if preset.contains(field.name.as_str()) => "true",
        None => "",
    }
}

/// The sentence must not say "I picked" over an answer the human only
/// accepted: that is the record claiming a choice nobody made.
fn pick_sentence(verdict: Option<&str>, labels: &[&str]) -> String {
    if verdict == Some(ACCEPTED) {
        format!("I kept the defaults: {}.", list(labels))
    } else {
        format!("I picked {}.", list(labels))
    }
}
