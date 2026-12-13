// سهل — واجهة سطح المكتب (Tauri). التبويب الأول: الأصناف والحسابات والخزائن.
// كل المنطق والحفظ في sahl_core عبر أوامر Tauri؛ الملف ده عرض وتفاعل فقط.

const invoke = (cmd, args) => window.__TAURI__.core.invoke(cmd, args || {});

const KINDS = [
  { kind: 'persons', title: 'الأشخاص', list: 'persons', placeholder: 'اكتب الاسم' },
  { kind: 'treasuries', title: 'الخزائن', list: 'treasuries', placeholder: 'اكتب الاسم' },
  { kind: 'accounts', title: 'الحسابات', list: 'accounts', placeholder: 'اكتب الاسم' },
  { kind: 'items', title: 'الأصناف', list: 'items', placeholder: 'اكتب الاسم' },
];

const state = { lists: null, dragging: null };
const subDrag = { from: null };

const el = (id) => document.getElementById(id);

function setStatus(text, isError) {
  const box = el('status');
  box.textContent = text || '';
  box.classList.toggle('error', !!isError);
}

function showError(err) {
  const text = typeof err === 'string' ? err : (err && err.message) || String(err);
  setStatus(text, true);
}

async function refresh() {
  try {
    state.lists = await invoke('lists');
    render();
  } catch (err) {
    showError(err);
  }
}

// ====================== العرض ======================

function render() {
  const root = el('columns');
  root.textContent = '';
  KINDS.forEach((cfg) => root.appendChild(renderColumn(cfg)));
}

function renderColumn(cfg) {
  const items = (state.lists && state.lists[cfg.list]) || [];
  const col = document.createElement('section');
  col.className = 'col';
  col.dataset.kind = cfg.kind;

  const head = document.createElement('div');
  head.className = 'col-head';
  const title = document.createElement('span');
  title.className = 'col-title';
  title.textContent = cfg.title;
  const count = document.createElement('span');
  count.className = 'col-count';
  count.textContent = String(items.length);
  head.append(title, count);

  const body = document.createElement('div');
  body.className = 'col-body';
  items.forEach((item, index) => body.appendChild(renderRow(cfg, item, index)));

  const add = document.createElement('div');
  add.className = 'addrow';
  const input = document.createElement('input');
  input.type = 'text';
  input.placeholder = cfg.placeholder;
  input.dataset.kind = cfg.kind;
  const btn = document.createElement('button');
  btn.type = 'button';
  btn.textContent = 'إضافة';
  const submit = () => addEntry(cfg.kind, input);
  btn.addEventListener('click', submit);
  input.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') submit();
  });
  add.append(input, btn);

  col.append(head, body, add);
  return col;
}

function renderRow(cfg, item, index) {
  const row = document.createElement('div');
  row.className = 'row';
  row.draggable = true;
  row.dataset.kind = cfg.kind;
  row.dataset.index = String(index);

  const num = document.createElement('span');
  num.className = 'num';
  num.textContent = String(index + 1);

  const name = document.createElement('span');
  name.className = 'name';
  name.textContent = item.name;

  row.append(num, name);

  if (cfg.kind === 'items' && item.service) {
    const b = document.createElement('span');
    b.className = 'badge grey';
    b.textContent = 'خدمي';
    row.appendChild(b);
  }
  if (cfg.kind === 'accounts' && item.subs && item.subs.length) {
    const b = document.createElement('span');
    b.className = 'badge';
    b.textContent = item.subs.length + ' فرعي';
    row.appendChild(b);
  }
  if (cfg.kind === 'persons') {
    const roles = [];
    if (item.supplier) roles.push('مورد');
    if (item.customer) roles.push('عميل');
    if (item.employee) roles.push('موظف');
    if (roles.length) {
      const b = document.createElement('span');
      b.className = 'badge';
      b.textContent = roles.join(' · ');
      row.appendChild(b);
    }
  }

  row.addEventListener('click', () => openDialog(cfg.kind, index));
  row.addEventListener('dragstart', (e) => {
    state.dragging = { kind: cfg.kind, index, startY: e.clientY || 0 };
    row.classList.add('dragging');
    const tr = el('trash');
    tr.hidden = false;
    tr.style.transform = '';
    e.dataTransfer.effectAllowed = 'move';
    e.dataTransfer.setData('text/plain', cfg.kind + ':' + index);
    // بدل مؤشر المنع: نسخة من السطر نفسه بتتحرك مع الماوس
    const ghost = row.cloneNode(true);
    ghost.style.cssText =
      'position:fixed;top:-1000px;left:-1000px;width:' + row.offsetWidth +
      'px;background:#fff;border:1px solid #14664a;border-radius:4px;padding:5px 8px;opacity:.95;box-shadow:0 4px 12px rgba(0,0,0,.15);';
    document.body.appendChild(ghost);
    if (e.dataTransfer.setDragImage) e.dataTransfer.setDragImage(ghost, 24, 16);
    setTimeout(() => ghost.remove(), 0);
  });
  row.addEventListener('dragend', () => {
    row.classList.remove('dragging');
    resetDrag();
  });
  row.addEventListener('dragover', (e) => {
    if (!state.dragging || state.dragging.kind !== cfg.kind) return;
    e.preventDefault();
    row.classList.add('drop-target');
  });
  row.addEventListener('dragleave', () => row.classList.remove('drop-target'));
  row.addEventListener('drop', (e) => {
    e.preventDefault();
    row.classList.remove('drop-target');
    if (!state.dragging || state.dragging.kind !== cfg.kind) return;
    const from = state.dragging.index;
    if (from !== index) reorder(cfg.kind, from, index);
  });

  return row;
}

// ====================== العمليات ======================

async function addEntry(kind, input) {
  const name = input.value.trim();
  if (!name) {
    setStatus('اكتب اسمًا أولًا', true);
    input.focus();
    return;
  }
  try {
    state.lists = await invoke('add_entry', { kind, name });
    input.value = '';
    setStatus('تمت الإضافة');
    render();
    const again = document.querySelector('.addrow input[data-kind="' + kind + '"]');
    if (again) again.focus();
  } catch (err) {
    showError(err);
  }
}

async function reorder(kind, from, to) {
  resetDrag();
  try {
    state.lists = await invoke('reorder_entry', { kind, from, to });
    setStatus('تم تغيير الترتيب');
    render();
  } catch (err) {
    showError(err);
  }
}

async function remove(kind, index) {
  resetDrag();
  try {
    state.lists = await invoke('delete_entry', { kind, index });
    setStatus('تم الحذف');
    render();
  } catch (err) {
    showError(err);
  }
}

// ====================== نافذة التعديل ======================

function openDialog(kind, index) {
  // كل نوع بيقرأ من قائمته هو: الخزينة من الخزائن والشخص من الأشخاص… إلخ
  const list = state.lists[kind] || [];
  const item = list[index];
  if (!item) return;
  if (kind === 'treasuries') {
    openTreasuryDialog(item, index);
    return;
  }
  if (kind === 'persons') {
    openPersonDialog(item, index);
    return;
  }
  if (kind === 'items') {
    openItemDialog(item, index);
    return;
  }
  openAccountDialog(item, index);
}

function dialogShell(title) {
  const box = el('dialog');
  box.textContent = '';
  const h = document.createElement('h2');
  h.textContent = title;
  const err = document.createElement('div');
  err.className = 'dialog-error';
  const actions = document.createElement('div');
  actions.className = 'dialog-actions';
  box.append(h, err, actions);
  el('backdrop').hidden = false;
  return { box, err, actions };
}

function closeDialog() {
  el('backdrop').hidden = true;
  el('dialog').textContent = '';
}

function field(labelText, value) {
  const wrap = document.createElement('div');
  wrap.className = 'field';
  const label = document.createElement('label');
  label.textContent = labelText;
  const input = document.createElement('input');
  input.type = 'text';
  input.value = value || '';
  wrap.append(label, input);
  return { wrap, input };
}

function dateField(labelText, value) {
  const f = field(labelText, value);
  f.input.type = 'date';
  return f;
}

// تأكيد جوه البرنامج بدل نافذة المتصفح (نقطة ٩)
function confirmDialog(title, text, okLabel) {
  return new Promise((resolve) => {
    const { box, err, actions } = dialogShell(title);
    const note = document.createElement('div');
    note.className = 'dialog-note';
    note.textContent = text;
    box.insertBefore(note, err.nextSibling);
    actions.append(
      button('إلغاء', '', () => {
        closeDialog();
        resolve(false);
      }),
      button(okLabel || 'تأكيد', 'danger', () => {
        closeDialog();
        resolve(true);
      })
    );
  });
}

function check(labelText, checked) {
  const wrap = document.createElement('label');
  const box = document.createElement('input');
  box.type = 'checkbox';
  box.checked = !!checked;
  const span = document.createElement('span');
  span.textContent = labelText;
  wrap.append(box, span);
  return { wrap, box };
}

function button(text, cls, onClick) {
  const b = document.createElement('button');
  b.type = 'button';
  b.textContent = text;
  if (cls) b.className = cls;
  b.addEventListener('click', onClick);
  return b;
}

function openTreasuryDialog(item, index) {
  const { box, err, actions } = dialogShell('بيانات الخزينة');
  const name = field('اسم الخزينة', item.name);
  box.insertBefore(name.wrap, err.nextSibling);

  actions.append(
    button('حذف الخزينة', 'danger', async () => {
      if (!confirm('حذف «' + item.name + '»؟')) return;
      await remove('treasuries', index);
      closeDialog();
    }),
    button('إلغاء', '', closeDialog),
    button('حفظ', 'primary', async () => {
      try {
        state.lists = await invoke('rename_entry', { kind: 'treasuries', index, name: name.input.value });
        setStatus('تم الحفظ');
        closeDialog();
        render();
      } catch (e) {
        err.textContent = typeof e === 'string' ? e : e.message;
      }
    })
  );
  name.input.focus();
}

function openPersonDialog(item, index) {
  const { box, err, actions } = dialogShell('بيانات الشخص');
  const name = field('اسم الشخص', item.name);
  const roles = document.createElement('div');
  roles.className = 'checks';
  const supplier = check('مورد', item.supplier);
  const customer = check('عميل', item.customer);
  const employee = check('موظف', item.employee);
  roles.append(supplier.wrap, customer.wrap, employee.wrap);
  const rolesField = document.createElement('div');
  rolesField.className = 'field';
  const rolesLabel = document.createElement('label');
  rolesLabel.textContent = 'الصفات';
  rolesField.append(rolesLabel, roles);
  box.insertBefore(name.wrap, err.nextSibling);
  box.insertBefore(rolesField, err.nextSibling);

  actions.append(
    button('حذف الشخص', 'danger', async () => {
      if (!confirm('حذف «' + item.name + '»؟')) return;
      await remove('persons', index);
      closeDialog();
    }),
    button('إلغاء', '', closeDialog),
    button('حفظ', 'primary', async () => {
      try {
        state.lists = await invoke('save_person', {
          id: item.id,
          name: name.input.value,
          supplier: supplier.box.checked,
          customer: customer.box.checked,
          employee: employee.box.checked,
        });
        setStatus('تم الحفظ');
        closeDialog();
        render();
      } catch (e) {
        err.textContent = typeof e === 'string' ? e : e.message;
      }
    })
  );
  name.input.focus();
}

function openItemDialog(item, index) {
  const { box, err, actions } = dialogShell('بيانات الصنف');
  const name = field('اسم الصنف', item.name);
  const service = check('صنف خدمي (بدون كمية، خارج تقرير المخزن)', item.service);
  const serviceField = document.createElement('div');
  serviceField.className = 'field';
  serviceField.append(service.wrap);
  box.insertBefore(serviceField, err.nextSibling);
  box.insertBefore(name.wrap, err.nextSibling);

  // زي الصورة: «حفظ» و«إلغاء» تحت يمين، و«حذف الصنف» تحت شمال
  actions.append(
    button('حفظ', 'primary', async () => {
      try {
        state.lists = await invoke('save_item', {
          id: item.id,
          name: name.input.value,
          service: service.box.checked,
        });
        setStatus('تم الحفظ');
        closeDialog();
        render();
      } catch (e) {
        err.textContent = typeof e === 'string' ? e : e.message;
      }
    }),
    button('إلغاء', '', closeDialog),
    button('حذف الصنف', 'danger', async () => {
      if (!confirm('حذف «' + item.name + '»؟')) return;
      await remove('items', index);
      closeDialog();
    })
  );
  name.input.focus();
}

function personOptions(selected) {
  const sel = document.createElement('select');
  const none = document.createElement('option');
  none.value = '0';
  none.textContent = 'بدون ربط بشخص';
  sel.appendChild(none);
  ((state.lists && state.lists.persons) || []).forEach((p) => {
    const o = document.createElement('option');
    o.value = String(p.id);
    o.textContent = p.name;
    sel.appendChild(o);
  });
  sel.value = selected ? String(selected) : '0';
  return sel;
}

function openAccountDialog(item, index) {
  const { box, err, actions } = dialogShell('بيانات الحساب');
  const name = field('اسم الحساب', item.name);
  box.insertBefore(name.wrap, err.nextSibling);

  const subsBox = document.createElement('div');
  subsBox.className = 'subs';
  const head = document.createElement('div');
  head.className = 'subs-head';
  const renderSubs = () => {
    const acc = state.lists.accounts[index];
    head.textContent = 'الحسابات الفرعية: ' + ((acc && acc.subs.length) || 0);
    subsBox.textContent = '';
    subsBox.appendChild(head);
    ((acc && acc.subs) || []).forEach((sub, i) => {
      const row = document.createElement('div');
      row.className = 'sub';
      row.draggable = true;
      row.dataset.index = String(i);
      const nm = document.createElement('span');
      nm.className = 'name';
      nm.textContent = sub.name;
      if (sub.person_name) {
        const badge = document.createElement('span');
        badge.className = 'badge';
        badge.textContent = sub.person_name;
        badge.style.marginInlineStart = '6px';
        nm.appendChild(document.createTextNode(' '));
        nm.appendChild(badge);
      }
      // السحب والإفلات بدل الأسهم: الترتيب الجديد بيتحفظ فورًا
      row.addEventListener('dragstart', (e) => {
        subDrag.from = i;
        row.classList.add('dragging');
        if (e.dataTransfer) {
          e.dataTransfer.effectAllowed = 'move';
          e.dataTransfer.setData('text/plain', 'sub:' + i);
        }
      });
      row.addEventListener('dragend', () => {
        subDrag.from = null;
        row.classList.remove('dragging');
        subsBox.querySelectorAll('.sub.drop-over').forEach((x) => x.classList.remove('drop-over'));
      });
      row.addEventListener('dragover', (e) => {
        if (subDrag.from === null || subDrag.from === i) return;
        e.preventDefault();
        row.classList.add('drop-over');
      });
      row.addEventListener('dragleave', () => row.classList.remove('drop-over'));
      row.addEventListener('drop', async (e) => {
        e.preventDefault();
        row.classList.remove('drop-over');
        const from = subDrag.from;
        subDrag.from = null;
        if (from === null || from === i) return;
        await subOp('reorder_sub', { account: index, from, to: i });
        renderSubs();
      });
      const ren = button('تعديل', '', async () => {
        const d = dialogShell('تعديل الحساب الفرعي');
        const nm2 = field('اسم الحساب الفرعي', sub.name);
        const pf = document.createElement('div');
        pf.className = 'field';
        const pl = document.createElement('label');
        pl.textContent = 'الشخص المرتبط';
        const ps = personOptions(sub.person);
        pf.append(pl, ps);
        d.box.insertBefore(nm2.wrap, d.err.nextSibling);
        d.box.insertBefore(pf, d.err.nextSibling);
        d.actions.append(
          button('إلغاء', '', closeDialog),
          button('حفظ', 'primary', async () => {
            try {
              state.lists = await invoke('rename_sub', {
                account: index,
                sub: i,
                name: nm2.input.value,
              });
              state.lists = await invoke('set_sub_person', {
                account: index,
                sub: i,
                person: Number(ps.value) || null,
              });
              setStatus('تم الحفظ');
              closeDialog();
              openAccountDialog(state.lists.accounts[index], index);
            } catch (e) {
              d.err.textContent = typeof e === 'string' ? e : e.message;
            }
          })
        );
        nm2.input.focus();
        nm2.input.select();
      });
      const del = button('حذف', 'danger', async () => {
        if (!confirm('حذف «' + sub.name + '»؟')) return;
        await subOp('delete_sub', { account: index, sub: i });
        renderSubs();
      });
      row.append(nm, ren, del);
      subsBox.appendChild(row);
    });
    const add = document.createElement('div');
    add.className = 'subs-add';
    const input = document.createElement('input');
    input.type = 'text';
    input.placeholder = 'اسم الحساب الفرعي';
    const pick = personOptions(null);
    pick.className = 'person-pick';
    const btn = button('إضافة', '', async () => {
      const v = input.value.trim();
      if (!v) return;
      await subOp('add_sub', {
        account: index,
        name: v,
        person: Number(pick.value) || null,
      });
      input.value = '';
      pick.value = '0';
      renderSubs();
    });
    input.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') btn.click();
    });
    add.append(pick, input, btn);
    subsBox.appendChild(add);
  };
  renderSubs();
  box.insertBefore(subsBox, err.nextSibling);

  actions.append(
    button('حفظ', 'primary', async () => {
      try {
        state.lists = await invoke('rename_entry', { kind: 'accounts', index, name: name.input.value });
        setStatus('تم الحفظ');
        closeDialog();
        render();
      } catch (e) {
        err.textContent = typeof e === 'string' ? e : e.message;
      }
    }),
    button('إلغاء', '', closeDialog),
    button('حذف الحساب', 'danger', async () => {
      // تأكيد حذف الحساب زي الأصل: نافذة النظام (النقطة ٩ كانت عن تأكيد حذف الفاتورة بس)
      if (!confirm('حذف «' + item.name + '»؟')) return;
      await remove('accounts', index);
      closeDialog();
    })
  );
  name.input.focus();
}

async function subOp(cmd, args) {
  try {
    state.lists = await invoke(cmd, args);
    setStatus('تم التحديث');
    render();
  } catch (err) {
    showError(err);
  }
}

// ====================== سلة الحذف ======================

function resetDrag() {
  state.dragging = null;
  const tr = el('trash');
  tr.hidden = true;
  tr.style.transform = '';
  tr.classList.remove('hot');
  el('trash-text').textContent = 'اسحب العنصر إلى هنا للحذف';
  document.querySelectorAll('.row.dragging, .row.drop-target').forEach((r) => {
    r.classList.remove('dragging');
    r.classList.remove('drop-target');
  });
}

// الماوس بينزل ناحية السلة: السلة بتطلع تقابله بمسافة أقل من حركة الماوس
document.addEventListener(
  'dragover',
  (e) => {
    if (!state.dragging) return;
    e.preventDefault();
    if (e.dataTransfer) e.dataTransfer.dropEffect = 'move';
    const dy = Math.max(0, (e.clientY || 0) - (state.dragging.startY || 0));
    const lift = Math.min(96, dy * 0.35);
    el('trash').style.transform = lift > 0 ? 'translateY(-' + lift + 'px)' : '';
  },
  true
);

(function wireTrash() {
  const trash = el('trash');
  trash.addEventListener('dragover', (e) => {
    if (!state.dragging) return;
    e.preventDefault();
    trash.classList.add('hot');
    el('trash-text').textContent = 'اترك العنصر ليتم حذفه';
  });
  trash.addEventListener('dragleave', () => {
    trash.classList.remove('hot');
    el('trash-text').textContent = 'اسحب العنصر إلى هنا للحذف';
  });
  trash.addEventListener('drop', async (e) => {
    e.preventDefault();
    trash.classList.remove('hot');
    el('trash-text').textContent = 'اسحب العنصر إلى هنا للحذف';
    if (!state.dragging) return;
    const { kind, index } = state.dragging;
    await remove(kind, index);
  });
})();

el('backdrop').addEventListener('click', (e) => {
  if (e.target === el('backdrop')) closeDialog();
});

// ====================== نسخة احتياطية / استعادة ======================

async function reloadAll() {
  await refresh();
  const active = document.querySelector('.tab.active');
  if (active && active.dataset.tab !== undefined) await showTab(Number(active.dataset.tab));
}

el('db-export').addEventListener('click', async () => {
  try {
    const msg = await invoke('db_export');
    setStatus(msg || '');
  } catch (e) {
    showError(e);
  }
});

el('db-import').addEventListener('click', async () => {
  try {
    const msg = await invoke('db_import');
    if (msg) {
      await reloadAll();
      setStatus(msg);
    }
  } catch (e) {
    showError(e);
  }
});


el('settings').addEventListener('click', () => openSettings());

// ====================== الكليك اليمين وتحديد النص ======================
// الكليك اليمين بيظهر بس جوه الحقول اللي بتتقبل كتابة (زي خانة النص).
// أي حتة تانية في البرنامج: مفيش قائمة، ومفيش تحديد نص.

const TEXT_INPUT_TYPES = [
  'text', 'number', 'search', 'tel', 'url', 'email',
  'password', 'date', 'time', 'datetime-local', 'month', 'week',
];

function isEditableTarget(target) {
  if (!target || target.nodeType !== 1) return false;
  if (target.isContentEditable) return true;
  const tag = target.tagName;
  if (tag === 'TEXTAREA') return true;
  if (tag === 'INPUT') {
    const type = (target.getAttribute('type') || 'text').toLowerCase();
    return TEXT_INPUT_TYPES.indexOf(type) >= 0;
  }
  return false;
}

document.addEventListener('contextmenu', (e) => {
  if (isEditableTarget(e.target)) return; // الحقل: نسيب القائمة تظهر
  e.preventDefault();
});


refresh();


// حقول التاريخ: الضغط في أي مكان في الحقل يفتح التقويم، والتاريخ المختار بيظهر في نفس الحقل
document.addEventListener('click', (e) => {
  const t = e.target;
  if (!(t instanceof HTMLInputElement) || t.type !== 'date') return;
  if (typeof t.showPicker !== 'function') return;
  try {
    t.showPicker();
  } catch (_) {
    /* المتصفح بيرفض لو الحقل مش في حالة تسمح — بنسيب السلوك الافتراضي */
  }
});
