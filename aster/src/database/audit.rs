use super::*;
use serde_json::Value;

// SQL identifiers and expressions come only from this fixed registry. The same
// projection drives both the historic snapshots and the live document viewer.
struct Source {
    table: &'static str,
    module: &'static str,
    day: &'static str,
    document: &'static str,
    fields: &'static str,
    kind: Kind,
}
use Kind::*;
enum Kind {
    Invoice,
    Reversible,
    Correction,
    Simple,
}
const SOURCES: &[Source] = &[
    Source {
        table: "purchase_documents",
        module: "Purchase",
        day: "invoice_date",
        document: "@.purchase_no",
        fields: "purchase_no supplier_name_snap supplier_invoice_no invoice_date status taxable_paise cgst_paise sgst_paise igst_paise total_paise notes",
        kind: Invoice,
    },
    Source {
        table: "sales_invoices",
        module: "Sale",
        day: "invoice_date",
        document: "@.invoice_no",
        fields: "invoice_no customer_name_snap invoice_date status taxable_paise cgst_paise sgst_paise igst_paise total_paise received_paise payment_mode notes",
        kind: Invoice,
    },
    Source {
        table: "sales_payments",
        module: "Invoice receipt",
        day: "payment_date",
        document: "'IP-'||@.id||' / '||(SELECT invoice_no FROM sales_invoices WHERE id=@.invoice_id)",
        fields: "invoice_id payment_date amount_paise payment_mode reference_no notes receipt_id",
        kind: Simple,
    },
    Source {
        table: "customer_receipts",
        module: "Customer receipt",
        day: "payment_date",
        document: "'CR-'||@.id",
        fields: "customer_name_snap payment_date amount_paise opening_paise payment_mode reference_no notes",
        kind: Reversible,
    },
    Source {
        table: "supplier_payments",
        module: "Supplier payment",
        day: "payment_date",
        document: "'SP-'||@.id",
        fields: "supplier_name_snap payment_date amount_paise opening_paise payment_mode reference_no notes",
        kind: Reversible,
    },
    Source {
        table: "purchase_returns",
        module: "Purchase return",
        day: "return_date",
        document: "@.return_no||' / '||(SELECT purchase_no FROM purchase_documents WHERE id=@.purchase_id)",
        fields: "return_no purchase_id return_date taxable cgst sgst igst total reason notes",
        kind: Reversible,
    },
    Source {
        table: "sales_returns",
        module: "Sales return",
        day: "return_date",
        document: "@.return_no||' / '||(SELECT invoice_no FROM sales_invoices WHERE id=@.invoice_id)",
        fields: "return_no invoice_id return_date taxable cgst sgst igst total reason notes",
        kind: Reversible,
    },
    Source {
        table: "stock_adjustments",
        module: "Stock adjustment",
        day: "adjustment_date",
        document: "'ADJ-'||@.id||' / '||(SELECT batch_no FROM batches WHERE id=@.batch_id)",
        fields: "batch_id adjustment_date reason notes before_quantity_milli after_quantity_milli before_free_milli after_free_milli reversal_of created_by",
        kind: Correction,
    },
    Source {
        table: "cash_vouchers",
        module: "Cash voucher",
        day: "day",
        document: "'CV-'||@.id",
        fields: "day amount reason actor reversal_of",
        kind: Correction,
    },
    Source {
        table: "cash_opening",
        module: "Opening cash",
        day: "",
        document: "'Opening cash'",
        fields: "amount actor",
        kind: Simple,
    },
];
pub fn modules() -> impl Iterator<Item = &'static str> {
    SOURCES.iter().map(|s| s.module)
}

impl Source {
    fn snapshot(&self, alias: &str) -> String {
        let extra = if matches!(self.kind, Reversible) {
            "created_by reversed_date reversed_by reversal_reason"
        } else {
            ""
        };
        let fields = self
            .fields
            .split_whitespace()
            .chain(extra.split_whitespace())
            .map(|f| format!("'{f}',{alias}.{f}"))
            .collect::<Vec<_>>()
            .join(",");
        format!("json_object({fields})")
    }
    fn trigger(&self, op: &str) -> String {
        let src = if op == "DELETE" { "OLD" } else { "NEW" };
        let before = if op == "INSERT" {
            "NULL".into()
        } else {
            self.snapshot("OLD")
        };
        let after = if op == "DELETE" {
            "NULL".into()
        } else {
            self.snapshot("NEW")
        };
        let mut day = if self.day.is_empty() {
            "(SELECT printf('%04d-04-01',financial_year_start) FROM aster_meta WHERE id=1)".into()
        } else {
            format!("{src}.{}", self.day)
        };
        let mut actor = "'Administrator'".to_string();
        let mut action = match op {
            "INSERT" => "'Posted'",
            "DELETE" => "'Cancelled'",
            _ => "'Edited'",
        };
        match self.kind {
            Reversible => {
                actor = format!("{src}.created_by");
                if op == "UPDATE" {
                    let reversed = "OLD.reversed_date IS NULL AND NEW.reversed_date IS NOT NULL";
                    day = format!("CASE WHEN {reversed} THEN NEW.reversed_date ELSE {day} END");
                    actor = format!(
                        "CASE WHEN {reversed} THEN NEW.reversed_by ELSE 'Administrator' END"
                    );
                    action = "CASE WHEN OLD.reversed_date IS NULL AND NEW.reversed_date IS NOT NULL THEN 'Reversed' ELSE 'Edited' END";
                }
            }
            Correction => {
                actor = format!(
                    "{src}.{}",
                    if self.table == "stock_adjustments" {
                        "created_by"
                    } else {
                        "actor"
                    }
                );
                if op == "INSERT" {
                    action = "CASE WHEN NEW.reversal_of IS NULL THEN 'Posted' ELSE 'Reversed' END";
                }
            }
            Invoice if op == "UPDATE" => {
                action = "CASE WHEN NEW.status='reversed' AND OLD.status<>NEW.status THEN 'Reversed' ELSE 'Edited' END"
            }
            Simple if self.table == "cash_opening" => actor = format!("{src}.actor"),
            _ => {}
        }
        if op == "DELETE" || (op == "UPDATE" && !matches!(self.kind, Reversible)) {
            actor = "'Administrator'".into();
        }
        let mut conditions = vec![];
        if op == "UPDATE" {
            conditions.push(format!("{before} IS NOT {after}"));
        }
        // Allocations are part of the parent receipt, not standalone receipts.
        if self.table == "sales_payments" {
            conditions.push(format!("{src}.receipt_id IS NULL"));
        }
        let when = if conditions.is_empty() {
            String::new()
        } else {
            format!("WHEN {}", conditions.join(" AND "))
        };
        let table = self.table;
        let module = self.module;
        let doc = self.document.replace('@', src);
        format!("CREATE TRIGGER audit_{table}_{op} AFTER {op} ON {table} {when}
    BEGIN
      INSERT INTO audit_events(day,module,action,document,source_id,actor,prior,result)
      VALUES({day},'{module}',{action},COALESCE({doc},'{module} #'||{src}.id),{src}.id,COALESCE(NULLIF({actor},''),'Administrator'),{before},{after});
    END;")
    }
}

pub(super) fn migrate(c: &Connection) -> rusqlite::Result<()> {
    let tx = c.unchecked_transaction()?;
    tx.execute_batch("CREATE TABLE audit_events(
 id INTEGER PRIMARY KEY, stamp TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
 day TEXT NOT NULL,module TEXT NOT NULL,action TEXT NOT NULL,document TEXT NOT NULL,
 source_id INTEGER NOT NULL,actor TEXT NOT NULL,prior TEXT,result TEXT);
 CREATE INDEX audit_day ON audit_events(day,id);
 CREATE INDEX audit_source ON audit_events(module,source_id,id);
 CREATE TRIGGER audit_no_update BEFORE UPDATE ON audit_events BEGIN SELECT RAISE(ABORT,'Read-only audit history'); END;
 CREATE TRIGGER audit_no_delete BEFORE DELETE ON audit_events BEGIN SELECT RAISE(ABORT,'Read-only audit history'); END;")?;
    for s in SOURCES {
        for op in ["INSERT", "UPDATE", "DELETE"] {
            tx.execute_batch(&s.trigger(op))?;
        }
    }
    tx.execute_batch("INSERT INTO schema_migrations(version) VALUES(17); PRAGMA user_version=17;")?;
    tx.commit()
}

#[derive(Default, Clone, PartialEq)]
pub struct Filter {
    pub query: String,
    pub module: String,
    pub action: String,
    pub from: String,
    pub to: String,
    pub offset: usize,
}
#[derive(Clone)]
pub struct Event {
    pub id: i64,
    pub stamp: String,
    pub day: String,
    pub module: String,
    pub action: String,
    pub document: String,
    pub actor: String,
    pub prior: Value,
    pub result: Value,
    source_id: i64,
}
fn err(e: rusqlite::Error) -> String {
    format!("Audit log: {e}")
}
pub const PAGE: usize = 100;
impl Database {
    pub fn audit_events(&self, year: i32, f: &Filter) -> Result<Vec<Event>, String> {
        let c = self.year_connection(year)?;
        let mut stmt=c.prepare("SELECT id,datetime(stamp,'localtime'),day,module,action,document,actor,prior,result,source_id
        FROM audit_events WHERE (?1='' OR module=?1) AND (?2='' OR action=?2)
        AND day>=?3 AND (?4='' OR day<=?4)
        AND (?5='' OR instr(lower(document||' '||actor||' '||coalesce(prior,'')||' '||coalesce(result,'')),lower(?5))>0)
        ORDER BY id DESC LIMIT ?6 OFFSET ?7").map_err(err)?;
        let rows = stmt
            .query_map(
                params![
                    f.module,
                    f.action,
                    f.from,
                    f.to,
                    f.query.trim(),
                    (PAGE + 1) as i64,
                    f.offset as i64
                ],
                |r| {
                    let decode = |i: usize| -> rusqlite::Result<Value> {
                        serde_json::from_str(
                            r.get::<_, Option<String>>(i)?.as_deref().unwrap_or("null"),
                        )
                        .map_err(|e| {
                            rusqlite::Error::FromSqlConversionFailure(
                                i,
                                rusqlite::types::Type::Text,
                                Box::new(e),
                            )
                        })
                    };
                    Ok(Event {
                        id: r.get(0)?,
                        stamp: r.get(1)?,
                        day: r.get(2)?,
                        module: r.get(3)?,
                        action: r.get(4)?,
                        document: r.get(5)?,
                        actor: r.get(6)?,
                        prior: decode(7)?,
                        result: decode(8)?,
                        source_id: r.get(9)?,
                    })
                },
            )
            .map_err(err)?;
        rows.collect::<Result<_, _>>().map_err(err)
    }
    pub fn audit_source(&self, year: i32, event: &Event) -> Result<Value, String> {
        let s = SOURCES
            .iter()
            .find(|s| s.module == event.module)
            .ok_or("Unknown document type")?;
        let c = self.year_connection(year)?;
        let sql = format!(
            "SELECT {} FROM {} x WHERE x.id=?1 AND ({})=?2
             AND NOT EXISTS(SELECT 1 FROM audit_events WHERE module=?3 AND source_id=?1
                            AND id>=?4 AND action='Cancelled')",
            s.snapshot("x"),
            s.table,
            s.document.replace('@', "x")
        );
        let json: String = c
            .query_row(
                &sql,
                params![event.source_id, event.document, event.module, event.id],
                |r| r.get(0),
            )
            .optional()
            .map_err(err)?
            .ok_or("Original document unavailable. The recorded values are still shown.")?;
        serde_json::from_str(&json).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn upgrade_starts_history_without_backdating_existing_documents() {
        let root = std::env::temp_dir().join(format!("aster-history-upgrade-{}", unique_stamp()));
        let db = Database::open_at(root.clone()).unwrap();
        let y = db.financial_years().unwrap()[0];
        let c = db.year_connection(y).unwrap();
        for source in SOURCES {
            for op in ["INSERT", "UPDATE", "DELETE"] {
                c.execute_batch(&format!("DROP TRIGGER audit_{}_{op};", source.table))
                    .unwrap();
            }
        }
        c.execute_batch(
            "DROP TABLE audit_events;
            DELETE FROM schema_migrations WHERE version=17;
            PRAGMA user_version=16;
            INSERT INTO cash_opening(id,amount,actor) VALUES(1,300,'Old');",
        )
        .unwrap();
        drop(c);
        assert!(db.audit_events(y, &Filter::default()).unwrap().is_empty());
        let c = db.year_connection(y).unwrap();
        c.execute("UPDATE cash_opening SET amount=350", []).unwrap();
        let events = db.audit_events(y, &Filter::default()).unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].prior["amount"], 300);
        assert_eq!(events[0].result["amount"], 350);
        assert_eq!(events[0].day, format!("{y}-04-01"));
        drop(c);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn history_is_atomic_read_only_and_year_scoped() {
        let root = std::env::temp_dir().join(format!("aster-audit-{}", unique_stamp()));
        let db = Database::open_at(root.clone()).unwrap();
        let y = db.financial_years().unwrap()[0];
        let day = format!("{y}-04-03");
        let next = format!("{y}-04-04");
        let c = db.year_connection(y).unwrap();
        c.execute_batch(
            "INSERT INTO suppliers(id,name) VALUES(1,'Sample');
 BEGIN;
 INSERT INTO cash_vouchers(day,amount,reason,actor) VALUES('2040-04-02',1500,'Transient','Demo');
 ROLLBACK;",
        )
        .unwrap();
        assert!(db.audit_events(y, &Filter::default()).unwrap().is_empty());
        c.execute("INSERT INTO supplier_payments(supplier_id,supplier_name_snap,payment_date,amount_paise,opening_paise,payment_mode,created_by) VALUES(1,'Sample',?1,1500,0,'Cash','Demo')",[&day]).unwrap();
        c.execute("UPDATE supplier_payments SET notes='Advance'", [])
            .unwrap();
        c.execute("UPDATE supplier_payments SET notes=notes", [])
            .unwrap();
        c.execute("UPDATE supplier_payments SET reversed_date=?1,reversed_by='Demo',reversal_reason='Duplicate',reversed_at=CURRENT_TIMESTAMP",[&next]).unwrap();
        let rows = db.audit_events(y, &Filter::default()).unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[2].action, "Posted");
        assert_eq!(rows[1].action, "Edited");
        assert_eq!(rows[1].prior["notes"], "");
        assert_eq!(rows[1].result["notes"], "Advance");
        assert_eq!(rows[0].action, "Reversed");
        assert_eq!(rows[0].day, next);
        assert_eq!(rows[0].actor, "Demo");
        assert!(rows[2].result["reversed_date"].is_null());
        assert_eq!(
            db.audit_source(y, &rows[2]).unwrap()["reversal_reason"],
            "Duplicate"
        );
        let f = Filter {
            module: "Supplier payment".into(),
            action: "Reversed".into(),
            query: "dupli".into(),
            from: next.clone(),
            to: next,
            ..Default::default()
        };
        assert_eq!(db.audit_events(y, &f).unwrap().len(), 1);
        assert!(
            db.audit_events(y, &Filter { to: day, ..f })
                .unwrap()
                .is_empty()
        );
        assert!(c.execute("DELETE FROM audit_events", []).is_err());
        assert!(
            c.execute("UPDATE audit_events SET actor='Other'", [])
                .is_err()
        );
        c.execute("DELETE FROM supplier_payments", []).unwrap();
        let deleted = db.audit_events(y, &Filter::default()).unwrap();
        assert_eq!(deleted[0].action, "Cancelled");
        assert!(db.audit_source(y, &deleted[0]).is_err());
        drop(c);
        db.create_financial_year(y + 1).unwrap();
        assert!(
            db.audit_events(y + 1, &Filter::default())
                .unwrap()
                .is_empty()
        );
        drop(db);
        let db = Database::open_at(root.clone()).unwrap();
        assert_eq!(db.audit_events(y, &Filter::default()).unwrap().len(), 4);
        fs::remove_dir_all(root).unwrap();
    }
}
