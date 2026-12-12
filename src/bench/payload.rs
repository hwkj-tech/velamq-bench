use std::{collections::BTreeMap, fmt::Write, sync::Arc};

use anyhow::{Context, Result, bail, ensure};
use chrono::{SecondsFormat, Utc};

use super::{BenchConfig, PayloadKind, build_payload, unix_timestamp_nanos};

const MAX_PAYLOAD: usize = 1024 * 1024;

#[derive(Debug)]
enum Part {
    Text(String),
    Id,
    Millis,
    Iso,
    Counter(usize),
}

/// Compiled once per workload, shared by all its publishers.
#[derive(Debug)]
pub struct PayloadProgram(Vec<Part>);

fn escaped(value: &str) -> String {
    let quoted = serde_json::to_string(value).expect("string serialization is infallible");
    quoted[1..quoted.len() - 1].to_owned()
}

impl PayloadProgram {
    pub(super) fn configure(config: &mut BenchConfig, kind: PayloadKind) -> Result<()> {
        let program = match kind {
            PayloadKind::FixedBytes {
                size,
                with_timestamp,
            } => {
                config.payload_size = size;
                config.payload_timestamp = with_timestamp;
                config.payload_program = None;
                return Ok(());
            }
            PayloadKind::Counter { width } => {
                ensure!(
                    (1..=MAX_PAYLOAD).contains(&width),
                    "counter width must be 1..1048576"
                );
                Self(vec![Part::Counter(width)])
            }
            PayloadKind::CsvReplay { .. } => {
                bail!("CSV replay is not supported. Select a fixed, JSON or counter payload.")
            }
            PayloadKind::JsonTemplate { template, vars } => Self::compile(&template, &vars)?,
        };
        let max_index = config
            .start_number
            .saturating_add(config.clients.saturating_sub(1) as u64);
        let id = escaped(&config.client_id_for(max_index));
        let max_size: usize = program
            .0
            .iter()
            .map(|part| match part {
                Part::Text(text) => text.len(),
                Part::Counter(width) => (*width).max(20),
                Part::Id => id.len(),
                Part::Millis => 20,
                Part::Iso => 32,
            })
            .sum();
        ensure!(
            max_size <= MAX_PAYLOAD,
            "generated payload must be <= 1048576 bytes"
        );
        let sample = program.render(&id, 1);
        if !matches!(program.0.as_slice(), [Part::Counter(w)] if *w > 0) {
            serde_json::from_slice::<serde_json::Value>(&sample)
                .context("invalid JSON payload template")?;
        }
        config.payload_size = sample.len();
        config.payload_timestamp = false;
        config.payload_program = Some(Arc::new(program));
        Ok(())
    }

    fn compile(mut template: &str, vars: &BTreeMap<String, String>) -> Result<Self> {
        let mut parts = Vec::new();
        while let Some((literal, tail)) = template.split_once("{{") {
            let (name, rest) = tail
                .split_once("}}")
                .context("unclosed JSON template variable")?;
            let name = name.trim();
            let source = vars.get(name).map(String::as_str).unwrap_or(name);
            let part = match source {
                "id" | "client_id" => Part::Id,
                "ts" | "now_ms" => Part::Millis,
                "now_iso" => Part::Iso,
                "counter" => Part::Counter(0),
                _ => {
                    bail!("unknown JSON variable {name}. Use client_id, now_ms, now_iso or counter")
                }
            };
            parts.push(Part::Text(literal.into()));
            parts.push(part);
            template = rest;
        }
        parts.push(Part::Text(template.into()));
        Ok(Self(parts))
    }

    fn render(&self, id: &str, seq: u64) -> Vec<u8> {
        let mut out = String::new();
        let mut now = None;
        for part in &self.0 {
            match part {
                Part::Text(text) => out.push_str(text),
                Part::Id => out.push_str(id),
                Part::Counter(width) => write!(out, "{seq:0width$}").unwrap(),
                Part::Millis => write!(
                    out,
                    "{}",
                    now.get_or_insert_with(Utc::now).timestamp_millis()
                )
                .unwrap(),
                Part::Iso => out.push_str(
                    &now.get_or_insert_with(Utc::now)
                        .to_rfc3339_opts(SecondsFormat::Millis, true),
                ),
            }
        }
        out.into_bytes()
    }
}

pub(super) fn generator<'a>(
    config: &'a BenchConfig,
    index: u64,
    client_id: &str,
) -> impl FnMut() -> Vec<u8> + 'a {
    let mut seq = 0_u64;
    let id = config
        .payload_program
        .as_ref()
        .map(|_| escaped(client_id))
        .unwrap_or_default();
    let fixed = if config.payload_program.is_none() && !config.payload_timestamp {
        build_payload(config.payload_size, index, None)
    } else {
        Vec::new()
    };
    move || {
        if let Some(program) = &config.payload_program {
            seq = seq.wrapping_add(1);
            program.render(&id, seq)
        } else if config.payload_timestamp {
            build_payload(config.payload_size, index, Some(unix_timestamp_nanos()))
        } else {
            fixed.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn payloads_render_escaped_client_ids_timestamps_and_per_client_sequences() {
        let mut config = BenchConfig::default();
        PayloadProgram::configure(
            &mut config,
            PayloadKind::JsonTemplate {
                template: r#"{"device":"{{id}}","time":{{ts}},"seq":{{counter}}}"#.into(),
                vars: [
                    ("id".into(), "client_id".into()),
                    ("ts".into(), "now_ms".into()),
                ]
                .into(),
            },
        )
        .unwrap();
        let mut next = generator(&config, 1, "a\"b");
        for seq in 1..=2 {
            let value: serde_json::Value = serde_json::from_slice(&next()).unwrap();
            assert_eq!(value["device"], "a\"b");
            assert!(value["time"].as_i64().unwrap() > 0);
            assert_eq!(value["seq"], seq);
        }
        drop(next);
        PayloadProgram::configure(&mut config, PayloadKind::Counter { width: 4 }).unwrap();
        let mut next = generator(&config, 1, "a");
        assert_eq!(next(), b"0001");
        assert_eq!(next(), b"0002");
        assert_eq!(generator(&config, 2, "b")(), b"0001");
    }

    #[test]
    fn invalid_templates_and_csv_do_not_fall_back_to_fixed_bytes() {
        for kind in [
            PayloadKind::CsvReplay {
                path: "unused".into(),
                column: "id".into(),
                loop_when_done: true,
            },
            PayloadKind::JsonTemplate {
                template: "{invalid}".into(),
                vars: Default::default(),
            },
            PayloadKind::Counter { width: 0 },
        ] {
            assert!(PayloadProgram::configure(&mut BenchConfig::default(), kind).is_err());
        }
    }
}
