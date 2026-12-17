// التراجع العام: صورة كاملة من البيانات قبل كل حركة، وآخر ٢٠ حركة.
//
// بنحتفظ بصورة JSON من قاعدة البيانات كلها قبل الحركة، والتراجع بيرجّع آخر صورة
// زي ما هي. مفيش «عكس حركة» لكل نوع، فمفيش احتمال غلط في الأرصدة.
// الستاك في الذاكرة بس: بيبدأ فاضي كل مرة البرنامج يتقفل ويفتح.

use serde::{Deserialize, Serialize};

use crate::model::Db;
use crate::settings::MatchingImport;

// أقصى عدد خطوات ممكن الرجوع فيها
pub const UNDO_MAX: usize = 20;

struct Step {
    label: String,
    snap: String,
}

// الصورة بتحتوي البيانات + تتبّع استيراد matching، لأن الاستيراد بيغيّر الاتنين مع بعض.
#[derive(Serialize)]
struct SnapRef<'a> {
    db: &'a Db,
    mi: &'a Option<MatchingImport>,
}

#[derive(Deserialize)]
struct SnapOwned {
    db: Db,
    #[serde(default)]
    mi: Option<MatchingImport>,
}

// حالة زر التراجع للواجهة
#[derive(Serialize, Clone)]
pub struct UndoState {
    pub can: bool,
    pub label: String,
}

// نتيجة التراجع: اسم الحركة اللي اترجع عنها + الحالة الجديدة
#[derive(Serialize, Clone)]
pub struct UndoDone {
    pub undone: String,
    pub can: bool,
    pub label: String,
}

#[derive(Default)]
pub struct UndoStack {
    steps: Vec<Step>,
}

impl UndoStack {
    pub fn new() -> Self {
        Self { steps: Vec::new() }
    }

    // بناخد صورة قبل الحركة؛ الاسم بيتحط بعدها بـ name_last لما نعرف تفاصيلها
    pub fn push(&mut self, db: &Db, mi: &Option<MatchingImport>) {
        let Ok(snap) = serde_json::to_string(&SnapRef { db, mi }) else {
            return;
        };
        self.steps.push(Step {
            label: String::new(),
            snap,
        });
        while self.steps.len() > UNDO_MAX {
            self.steps.remove(0);
        }
    }

    pub fn name_last(&mut self, label: impl Into<String>) {
        if let Some(s) = self.steps.last_mut() {
            s.label = label.into();
        }
    }

    // نشيل الصورة الأخيرة (لما الحركة تفشل، مفيش حاجة نرجعها)
    pub fn drop_last(&mut self) {
        self.steps.pop();
    }

    pub fn state(&self) -> UndoState {
        match self.steps.last() {
            Some(s) => UndoState {
                can: true,
                label: s.label.clone(),
            },
            None => UndoState {
                can: false,
                label: String::new(),
            },
        }
    }

    // بيرجّع اسم الحركة والبيانات اللي قبلها
    pub fn pop(&mut self) -> Option<(String, Db, Option<MatchingImport>)> {
        let s = self.steps.pop()?;
        let snap: SnapOwned = serde_json::from_str(&s.snap).ok()?;
        Some((s.label, snap.db, snap.mi))
    }

    pub fn clear(&mut self) {
        self.steps.clear();
    }

    pub fn len(&self) -> usize {
        self.steps.len()
    }

    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }
}
