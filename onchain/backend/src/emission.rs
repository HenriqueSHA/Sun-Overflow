//! Brazilian grid (SIN) emission factors and the avoided-CO2 calculation.
//!
//! Avoided emissions use the MCTI **combined margin** (CDM methodology for solar and wind):
//!   EF_CM = 0.75 x operating margin (monthly) + 0.25 x build margin (yearly)
//! Each batch uses the factor of the month it started in (Brazil time, UTC-3).
use std::path::Path;

use chrono::{DateTime, FixedOffset};
use rusqlite::{params, Connection};

/// CDM weights for solar and wind (operating margin, build margin).
pub const W_OM: f64 = 0.75;
pub const W_BM: f64 = 0.25;

#[derive(Clone, Debug, PartialEq)]
pub struct Factor {
    pub month: String, // "YYYY-MM"
    pub om: f64,       // operating margin, tCO2/MWh
    pub bm: f64,       // build margin, tCO2/MWh
    pub status: String, // "official" | "placeholder"
    pub source: String,
}

impl Factor {
    pub fn combined(&self) -> f64 {
        W_OM * self.om + W_BM * self.bm
    }
}

/// Factor chosen for one batch.
#[derive(Clone, Debug, PartialEq)]
pub struct Picked {
    pub month: String,
    pub ef_cm: f64,
    /// True when the batch month has no published factor or the value is a placeholder.
    pub provisional: bool,
    pub source: String,
}

/// "YYYY-MM" of a unix timestamp in Brazil time (UTC-3, no daylight saving since 2019).
pub fn month_of(ts: i64) -> String {
    let brt = FixedOffset::west_opt(3 * 3600).unwrap();
    DateTime::from_timestamp(ts, 0).unwrap_or_default().with_timezone(&brt).format("%Y-%m").to_string()
}

/// Picks the factor for the month of `ts`. Without that month, falls back to the latest
/// earlier month (or the earliest one, if all are later) and marks it provisional.
pub fn pick(factors: &[Factor], ts: i64) -> Option<Picked> {
    let month = month_of(ts);
    let f = factors
        .iter()
        .filter(|f| f.month <= month)
        .max_by(|a, b| a.month.cmp(&b.month))
        .or_else(|| factors.iter().min_by(|a, b| a.month.cmp(&b.month)))?;
    Some(Picked {
        month: f.month.clone(),
        ef_cm: f.combined(),
        provisional: f.month != month || f.status != "official",
        source: f.source.clone(),
    })
}

/// Parses the CSV: `month,om_tco2_mwh,bm_tco2_mwh,status,source` (header and `#` lines ignored;
/// `source` is the last column and may contain commas).
pub fn parse_csv(text: &str) -> anyhow::Result<Vec<Factor>> {
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("month,") {
            continue;
        }
        let cols: Vec<&str> = line.splitn(5, ',').map(str::trim).collect();
        let bad = |what: &str| anyhow::anyhow!("emission factors line {}: {what}: {line}", n + 1);
        if cols.len() != 5 {
            return Err(bad("expected 5 columns"));
        }
        let month = cols[0];
        if month.len() != 7 || month.as_bytes()[4] != b'-' || month[5..].parse::<u8>().map_or(true, |m| !(1..=12).contains(&m)) {
            return Err(bad("month must be YYYY-MM"));
        }
        let num = |s: &str| s.parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0 && *v < 2.0);
        let (om, bm) = match (num(cols[1]), num(cols[2])) {
            (Some(om), Some(bm)) => (om, bm),
            _ => return Err(bad("factors must be numbers in tCO2/MWh between 0 and 2")),
        };
        if cols[3] != "official" && cols[3] != "placeholder" {
            return Err(bad("status must be official or placeholder"));
        }
        out.push(Factor { month: month.into(), om, bm, status: cols[3].into(), source: cols[4].into() });
    }
    if out.is_empty() {
        anyhow::bail!("no emission factors in the file");
    }
    Ok(out)
}

/// Loads the CSV into the `emission_factors` table (replacing its content) and
/// (re)computes the factor of every batch that has none yet or a provisional one.
/// Batches with an official factor keep it, so past numbers stay auditable.
pub fn sync(db: &mut Connection, csv: &Path) -> anyhow::Result<()> {
    let text = std::fs::read_to_string(csv)
        .map_err(|e| anyhow::anyhow!("emission factors file {}: {e} (set EMISSION_FACTORS_CSV)", csv.display()))?;
    let factors = parse_csv(&text)?;
    let tx = db.transaction()?;
    tx.execute("DELETE FROM emission_factors", [])?;
    for f in &factors {
        tx.execute(
            "INSERT INTO emission_factors (month, om, bm, status, source) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![f.month, f.om, f.bm, f.status, f.source],
        )?;
    }
    let todo: Vec<(i64, i64)> = tx
        .prepare("SELECT id, start_ts FROM batches WHERE ef_cm IS NULL OR ef_provisional = 1")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (id, start_ts) in &todo {
        set_batch_factor(&tx, *id, pick(&factors, *start_ts).as_ref())?;
    }
    tx.commit()?;
    let placeholders = factors.iter().filter(|f| f.status != "official").count();
    println!(
        "[co2] {} months of combined-margin factors loaded ({placeholders} placeholder), {} batches updated",
        factors.len(),
        todo.len()
    );
    if placeholders > 0 {
        eprintln!("[co2] WARNING: placeholder factors in use; load the official MCTI values into {}", csv.display());
    }
    Ok(())
}

pub fn load(db: &Connection) -> rusqlite::Result<Vec<Factor>> {
    db.prepare("SELECT month, om, bm, status, source FROM emission_factors ORDER BY month")?
        .query_map([], |r| {
            Ok(Factor { month: r.get(0)?, om: r.get(1)?, bm: r.get(2)?, status: r.get(3)?, source: r.get(4)? })
        })?
        .collect()
}

pub fn set_batch_factor(db: &Connection, batch_id: i64, p: Option<&Picked>) -> rusqlite::Result<()> {
    db.execute(
        "UPDATE batches SET ef_month = ?2, ef_cm = ?3, ef_provisional = ?4, ef_source = ?5 WHERE id = ?1",
        params![batch_id, p.map(|p| &p.month), p.map(|p| p.ef_cm), p.map(|p| p.provisional), p.map(|p| &p.source)],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(month: &str, om: f64, bm: f64, status: &str) -> Factor {
        Factor { month: month.into(), om, bm, status: status.into(), source: format!("src {month}") }
    }

    // 2026-12-04T23:19:01-03:00
    const DEC_4: i64 = 1_796_437_141;

    #[test]
    fn month_uses_brazil_time() {
        assert_eq!(month_of(DEC_4), "2026-12");
        // 2026-12-01T02:30:00Z is still 2026-11-30 23:30 in Brazil
        assert_eq!(month_of(1_796_092_200), "2026-11");
        // 2026-12-01T03:00:00Z is 2026-12-01 00:00 in Brazil
        assert_eq!(month_of(1_796_094_000), "2026-12");
    }

    #[test]
    fn combined_margin_uses_cdm_weights() {
        let x = f("2026-12", 0.4, 0.08, "official");
        assert!((x.combined() - (0.75 * 0.4 + 0.25 * 0.08)).abs() < 1e-12);
    }

    #[test]
    fn exact_official_month_is_final() {
        let fs = [f("2026-11", 0.5, 0.1, "official"), f("2026-12", 0.4, 0.08, "official")];
        let p = pick(&fs, DEC_4).unwrap();
        assert_eq!((p.month.as_str(), p.provisional), ("2026-12", false));
        assert!((p.ef_cm - 0.32).abs() < 1e-12);
    }

    #[test]
    fn missing_month_falls_back_to_latest_earlier_as_provisional() {
        let fs = [f("2026-09", 0.6, 0.1, "official"), f("2026-10", 0.5, 0.1, "official"), f("2027-02", 0.3, 0.1, "official")];
        let p = pick(&fs, DEC_4).unwrap();
        assert_eq!((p.month.as_str(), p.provisional), ("2026-10", true));
    }

    #[test]
    fn only_later_months_use_the_earliest_as_provisional() {
        let fs = [f("2027-03", 0.3, 0.1, "official"), f("2027-01", 0.5, 0.1, "official")];
        let p = pick(&fs, DEC_4).unwrap();
        assert_eq!((p.month.as_str(), p.provisional), ("2027-01", true));
    }

    #[test]
    fn placeholder_is_always_provisional() {
        let p = pick(&[f("2026-12", 0.04, 0.04, "placeholder")], DEC_4).unwrap();
        assert!(p.provisional);
        assert!(pick(&[], DEC_4).is_none());
    }

    #[test]
    fn parses_csv_and_rejects_bad_lines() {
        let ok = "month,om_tco2_mwh,bm_tco2_mwh,status,source\n# comment\n\n2026-12, 0.4 ,0.08,official,MCTI, planilha dez/2026\n";
        let v = parse_csv(ok).unwrap();
        assert_eq!(v, vec![Factor { month: "2026-12".into(), om: 0.4, bm: 0.08, status: "official".into(), source: "MCTI, planilha dez/2026".into() }]);
        for bad in ["2026-13,0.4,0.1,official,x", "2026-12,abc,0.1,official,x", "2026-12,0.4,0.1,final,x", "2026-12,0.4,0.1", "2026-12,40,0.1,official,x", ""] {
            assert!(parse_csv(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn sync_fills_new_and_provisional_batches_but_keeps_official_ones() {
        let dir = std::env::temp_dir().join(format!("sun-co2-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut db = crate::db::open(&dir.join("t.db")).unwrap();
        let ins = |id: i64, ts: i64| {
            db.execute(
                "INSERT INTO batches (id, device_id, chain_index, start_ts, end_ts, energy_mwh, counter_mwh,
                   reading_count, merkle_root, batch_pda, tx_sig, cluster, anchored_at)
                 VALUES (?1, 'd', ?1, ?2, ?2 + 60, 500, 0, 30, x'00', 'p', 's', 'localnet', 0)",
                params![id, ts],
            )
            .unwrap();
        };
        ins(1, DEC_4);
        ins(2, DEC_4);
        let csv = dir.join("f.csv");
        std::fs::write(&csv, "2026-12,0.04,0.04,placeholder,old\n").unwrap();
        sync(&mut db, &csv).unwrap();
        // batch 2 gets an official factor by hand; batch 1 stays provisional
        set_batch_factor(&db, 2, Some(&Picked { month: "2026-12".into(), ef_cm: 0.2, provisional: false, source: "manual".into() })).unwrap();

        std::fs::write(&csv, "2026-12,0.4,0.08,official,MCTI\n").unwrap();
        sync(&mut db, &csv).unwrap();
        let row = |id: i64| -> (f64, bool, String) {
            db.query_row("SELECT ef_cm, ef_provisional, ef_source FROM batches WHERE id = ?1", [id], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .unwrap()
        };
        let (cm1, prov1, src1) = row(1);
        assert!((cm1 - 0.32).abs() < 1e-12);
        assert_eq!((prov1, src1.as_str()), (false, "MCTI"));
        assert_eq!(row(2), (0.2, false, "manual".to_string()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
