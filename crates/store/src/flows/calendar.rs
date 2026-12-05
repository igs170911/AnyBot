//! What the calendar reads for a stretch of time (wiki 17 FR-sch-14, 15): the
//! runs of some workflows, worked out from the event table.

use rusqlite::{Connection, params_from_iter};

use super::runs::{RUN_COLUMNS, run_of};
use crate::{Db, FlowRun, Result};

/// One run on the calendar, with the first conversation a Bot worked in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalendarRun {
    /// The run.
    pub run: FlowRun,
    /// The conversation of its first Bot card, if one started.
    pub thread_id: Option<i64>,
    /// A Bot's turn in it changed something and never checked it (wiki 17
    /// FR-sch-16: the `turn.note` of 09-2 FR-rule-18).
    pub unverified: bool,
}

fn marks(n: usize) -> String {
    vec!["?"; n].join(", ")
}

fn runs_in(c: &Connection, flows: &[i64], from: i64, to: i64) -> Result<Vec<CalendarRun>> {
    let cols = RUN_COLUMNS
        .split(", ")
        .map(|c| format!("r.{c}"))
        .collect::<Vec<_>>()
        .join(", ");
    let sql = format!(
        "SELECT {cols},
                (SELECT s.thread_id FROM flow_steps s
                  WHERE s.run_id = r.id AND s.thread_id IS NOT NULL
                  ORDER BY s.node LIMIT 1),
                EXISTS (SELECT 1 FROM flow_steps s JOIN events e ON e.thread_id = s.thread_id
                  WHERE s.run_id = r.id AND e.kind = 'turn.note'
                    AND e.body LIKE '%rule_unverified%')
           FROM flow_runs r
          WHERE COALESCE(r.started_ms, r.created_ms) BETWEEN ?1 AND ?2
            AND r.flow_id IN ({})
          ORDER BY COALESCE(r.started_ms, r.created_ms), r.id",
        marks(flows.len())
    );
    let mut args: Vec<i64> = vec![from, to];
    args.extend_from_slice(flows);
    let mut st = c.prepare(&sql)?;
    let rows = st.query_map(params_from_iter(args), |r| {
        Ok(CalendarRun {
            run: run_of(r)?,
            thread_id: r.get(11)?,
            unverified: r.get(12)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

impl Db {
    /// The runs of `flows` that began between `from` and `to` (ms), oldest
    /// first.
    pub async fn calendar_runs(
        &self,
        flows: &[i64],
        from: i64,
        to: i64,
    ) -> Result<Vec<CalendarRun>> {
        if flows.is_empty() {
            return Ok(Vec::new());
        }
        let flows = flows.to_vec();
        self.read(move |c| runs_in(c, &flows, from, to)).await
    }
}
