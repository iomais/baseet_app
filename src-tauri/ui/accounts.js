// سهل — تبويب الحسابات: كومبو الحساب الرئيسي + تاجات الحسابات الفرعية + كشف الحساب.
// الحسابات وحساباتها في sahl_core؛ الملف ده عرض وتفاعل فقط.

const acState = { view: null, main: 0, cur: null, month: '', mode: 'ledger', ledger: null };

const AC_MONTHS = ['يناير','فبراير','مارس','أبريل','مايو','يونيو','يوليو','أغسطس','سبتمبر','أكتوبر','نوفمبر','ديسمبر'];
function acMonthLabel(k) { const y = k.slice(0, 4); const m = Number(k.slice(5, 7)); return (AC_MONTHS[m - 1] || '') + ' ' + y; }
function acMonthNow() { const d = new Date(); return d.getFullYear() + '-' + String(d.getMonth() + 1).padStart(2, '0'); }
function acMonthShift(k, n) { const y = Number(k.slice(0, 4)); const m = Number(k.slice(5, 7)) - 1 + n; const t = y * 12 + m; return String(Math.floor(t / 12)).padStart(4, '0') + '-' + String(((t % 12) + 12) % 12 + 1).padStart(2, '0'); }
function acMonthEnd(k) { const y = Number(k.slice(0, 4)); const m = Number(k.slice(5, 7)); const d = new Date(y, m, 0).getDate(); return k + '-' + String(d).padStart(2, '0'); }
function acDate(iso) { const p = String(iso || '').split('-'); return p.length === 3 ? p[2] + '/' + p[1] + '/' + p[0] : String(iso || ''); }

function acDefaults() {
  const today = new Date();
  const y = today.getFullYear();
  const m = String(today.getMonth() + 1).padStart(2, '0');
  if (!el('acc-from').value) el('acc-from').value = y + '-' + m + '-01';
  if (!el('acc-to').value) el('acc-to').value = y + '-' + m + '-' + String(today.getDate()).padStart(2, '0');
}

async function openAccounts() {
  acDefaults();
  try {
    acState.view = await invoke('accounts_view');
    renderAccounts();
    setStatus('');
  } catch (e) {
    showError(e);
  }
}

// الحسابات الرئيسية: من ليستة الحسابات، ولو مش متاحة نستخدم صفوف accounts_view
function acMains() {
  const ls = typeof state !== 'undefined' && state.lists && state.lists.accounts ? state.lists.accounts : [];
  if (ls.length) return ls.map((a) => ({ id: a.id, name: a.name }));
  const out = [];
  const rows = acState.view && acState.view.rows ? acState.view.rows : [];
  rows.forEach((r) => {
    if (!out.some((m) => m.id === r.acc)) out.push({ id: r.acc, name: r.account });
  });
  return out;
}

function acSubs() {
  const rows = acState.view && acState.view.rows ? acState.view.rows : [];
  return rows.filter((r) => r.acc === acState.main);
}

function renderAccounts() {
  const mains = acMains();
  const sel = el('acc-main');
  sel.textContent = '';
  mains.forEach((m) => {
    const o = document.createElement('option');
    o.value = String(m.id);
    o.textContent = m.name;
    sel.appendChild(o);
  });
  if (!mains.some((m) => m.id === acState.main)) {
    acState.main = mains.length ? mains[0].id : 0;
    acState.cur = null;
  }
  sel.value = String(acState.main);
  sel.disabled = mains.length === 0;
  acFillMonths();
  renderChips();
  acLoad();
}

// تاجات الحسابات الفرعية بشكل TagChip: + في غير المختار، × في المختار، والاسم في وسط التاج
function renderChips() {
  const wrap = el('acc-chips');
  wrap.textContent = '';
  const subs = acSubs();
  el('acc-chips-empty').hidden = subs.length > 0;

  const valid = acState.cur && subs.some((r) => r.sub === acState.cur.sub);
  if (subs.length && !valid) acState.cur = { acc: subs[0].acc, sub: subs[0].sub };
  if (!subs.length) acState.cur = null;

  subs.forEach((r) => {
    const on = acState.cur && acState.cur.sub === r.sub;
    const chip = document.createElement('button');
    chip.type = 'button';
    chip.className = 'tag-chip' + (on ? ' on' : '');
    chip.title = on ? 'الحساب المفتوح دلوقتي' : 'اضغط لعرض كشف الحساب';
    const name = document.createElement('span');
    name.className = 'tag-name';
    name.textContent = r.sub_name;
    const sign = document.createElement('span');
    sign.className = 'sign';
    sign.textContent = on ? '×' : '+';
    chip.appendChild(name);
    chip.appendChild(sign);
    chip.addEventListener('click', () => {
      if (acState.cur && acState.cur.sub === r.sub) return;
      acState.cur = { acc: r.acc, sub: r.sub };
      renderChips();
      acLoad();
    });
    wrap.appendChild(chip);
  });
}

// تعبئة قائمة الشهور: آخر 18 شهر + الشهر المختار
function acFillMonths() {
  const sel = el('acc-month');
  if (!sel) return;
  if (!acState.month) acState.month = acMonthNow();
  sel.textContent = '';
  const list = [];
  let k = acMonthNow();
  for (let i = 0; i < 18; i++) { list.push(k); k = acMonthShift(k, -1); }
  if (list.indexOf(acState.month) < 0) list.push(acState.month);
  list.forEach((m) => {
    const o = document.createElement('option');
    o.value = m;
    o.textContent = acMonthLabel(m);
    sel.appendChild(o);
  });
  sel.value = acState.month;
}

function acLoad() {
  if (!acState.cur) {
    clearAccountStmt();
    return;
  }
  if (acState.mode === 'ledger') {
    loadLedger(acState.cur.acc, acState.cur.sub);
    return;
  }
  // كشف الحساب: مدى الشهر المختار
  el('acc-from').value = acState.month + '-01';
  el('acc-to').value = acMonthEnd(acState.month);
  openAccountStmt(acState.cur.acc, acState.cur.sub);
}

// ====================== دفتر المورد ======================

async function loadLedger(acc, sub) {
  try {
    const dto = await invoke('trader_ledger', { acc, sub, month: acState.month });
    renderLedger(dto);
    setStatus('');
  } catch (e) {
    showError(e);
  }
}

function ledgerCell(tr, value, cls) {
  const td = document.createElement('td');
  td.textContent = value || '';
  if (cls) td.className = cls;
  tr.appendChild(td);
  return td;
}

function renderLedger(dto) {
  acState.ledger = dto;
  el('acc-ledger-wrap').hidden = false;
  el('acc-stmt-wrap').hidden = true;
  el('acc-stmt-foot').hidden = true;
  el('acc-stmt-title').textContent = dto.summary;
  el('acc-prev').disabled = !dto.has_prev;
  el('acc-next').disabled = !dto.has_next;
  el('acc-month').value = dto.month;

  const body = el('acc-ledger-rows');
  body.textContent = '';
  const c = dto.carry;
  const carry = document.createElement('tr');
  carry.className = 'opening';
  ledgerCell(carry, acDate(dto.carry_date), 'c-date');
  ledgerCell(carry, 'ترحيل', 'c-item');
  ledgerCell(carry, 'مقفول', 'c-src');
  ledgerCell(carry, c.qty_text, 'c-num');
  ledgerCell(carry, c.cows_text, 'c-num');
  ledgerCell(carry, c.goats_text, 'c-num');
  ledgerCell(carry, c.sheep_text, 'c-num');
  ledgerCell(carry, '', 'c-num');
  ledgerCell(carry, c.total_text, 'c-num');
  ledgerCell(carry, c.paid_text, 'c-num');
  ledgerCell(carry, 'رصيد الشهر اللي فات', 'c-notes');
  ledgerCell(carry, c.balance_text, 'c-num c-bal' + (c.balance < -0.005 ? ' neg' : ''));
  body.appendChild(carry);

  (dto.rows || []).forEach((r) => {
    const tr = document.createElement('tr');
    ledgerCell(tr, r.date, 'c-date');
    ledgerCell(tr, r.movement, 'c-item');
    ledgerCell(tr, r.source, 'c-src');
    ledgerCell(tr, r.qty_text, 'c-num');
    ledgerCell(tr, r.cows_text, 'c-num');
    ledgerCell(tr, r.goats_text, 'c-num');
    ledgerCell(tr, r.sheep_text, 'c-num');
    ledgerCell(tr, r.price_text, 'c-num');
    ledgerCell(tr, r.total_text, 'c-num');
    ledgerCell(tr, r.paid_text, 'c-num');
    ledgerCell(tr, r.notes, 'c-notes');
    ledgerCell(tr, r.balance_text, 'c-num c-bal' + (r.neg ? ' neg' : ''));
    if (r.tx !== -1) {
      tr.classList.add('clickable');
      tr.title = 'افتح السند';
      tr.addEventListener('click', () => openTxRow(r.tx));
    } else if (r.inv >= 0 && typeof openInvoiceAt === 'function') {
      tr.classList.add('clickable');
      tr.title = 'ضغطتان تفتحان الفاتورة';
      tr.addEventListener('dblclick', () => openInvoiceAt(r.inv));
    }
    body.appendChild(tr);
  });

  const foot = el('acc-ledger-foot');
  foot.textContent = '';
  const t = dto.totals;
  const ftr = document.createElement('tr');
  ftr.className = 'opening';
  const th = document.createElement('td');
  th.colSpan = 3;
  th.textContent = 'الإجمالي (شامل الترحيل)';
  ftr.appendChild(th);
  ledgerCell(ftr, t.qty_text, 'c-num');
  ledgerCell(ftr, t.cows_text, 'c-num');
  ledgerCell(ftr, t.goats_text, 'c-num');
  ledgerCell(ftr, t.sheep_text, 'c-num');
  ledgerCell(ftr, '', 'c-num');
  ledgerCell(ftr, t.total_text, 'c-num');
  ledgerCell(ftr, t.paid_text, 'c-num');
  ledgerCell(ftr, dto.side ? 'الرصيد (' + dto.side + ')' : 'الرصيد', 'c-notes');
  ledgerCell(ftr, dto.balance_text, 'c-num c-bal' + (dto.balance < -0.005 ? ' neg' : ''));
  foot.appendChild(ftr);
}

function clearAccountStmt() {
  el('acc-ledger-rows').textContent = '';
  el('acc-ledger-foot').textContent = '';
  el('acc-stmt-title').textContent = 'كشف الحساب';
  el('acc-stmt-rows').textContent = '';
  el('acc-stmt-side').textContent = 'الرصيد';
  el('acc-sum-debit').textContent = '0';
  el('acc-sum-credit').textContent = '0';
  const total = el('acc-stmt-total');
  total.textContent = '0';
  total.className = 'total-value';
  el('acc-pay').disabled = true;
  el('acc-collect').disabled = true;
}

async function openAccountStmt(acc, sub) {
  acState.cur = { acc, sub };
  const from = el('acc-from').value.trim();
  const to = el('acc-to').value.trim();
  try {
    const dto = await invoke('account_statement', { acc, sub, from, to });
    renderAccountStmt(dto);
    setStatus('');
  } catch (e) {
    showError(e);
  }
}

function renderAccountStmt(dto) {
  el('acc-ledger-wrap').hidden = true;
  el('acc-stmt-wrap').hidden = false;
  el('acc-stmt-foot').hidden = false;
  el('acc-from').value = dto.from;
  el('acc-to').value = dto.to;
  el('acc-stmt-title').textContent = 'كشف حساب: ' + dto.title;
  el('acc-pay').disabled = false;
  el('acc-collect').disabled = false;

  const body = el('acc-stmt-rows');
  body.textContent = '';
  dto.rows.forEach((r) => {
    const tr = document.createElement('tr');
    const isOpening = r.inv === -1 && r.tx === -1;
    if (isOpening) tr.className = 'opening';
    const cells = [r.date, r.movement, r.debit, r.credit, r.balance];
    cells.forEach((value, i) => {
      const td = document.createElement('td');
      td.textContent = value || '';
      if (i === 0) td.className = 'c-date';
      else if (i === 1) td.className = 'c-item';
      else {
        td.className = 'c-num';
        if (i === 4 && r.neg) td.className = 'c-num neg';
      }
      td.classList.add('pickable');
      td.addEventListener('click', () => {
        body.querySelectorAll('td.picked').forEach((x) => x.classList.remove('picked'));
        body.querySelectorAll('tr.sel-row').forEach((x) => x.classList.remove('sel-row'));
        td.classList.add('picked');
        tr.classList.add('sel-row');
      });
      tr.appendChild(td);
    });
    if (r.tx !== -1) {
      tr.classList.add('clickable');
      tr.title = 'اضغط لتعديل حركة السداد';
      tr.addEventListener('click', () => openTxRow(r.tx));
    } else if (typeof r.inv === 'number' && r.inv >= 0) {
      tr.classList.add('clickable');
      tr.title = 'ضغطة تحدد الخانة • ضغطتان تفتحان الفاتورة';
      tr.addEventListener('dblclick', () => openInvoiceAt(r.inv));
    }
    body.appendChild(tr);
  });

  el('acc-sum-debit').textContent = dto.debit_total_text || '0';
  el('acc-sum-credit').textContent = dto.credit_total_text || '0';
  el('acc-stmt-side').textContent = dto.side ? 'الرصيد (' + dto.side + ')' : 'الرصيد';
  const total = el('acc-stmt-total');
  total.textContent = dto.balance_text;
  total.className = 'total-value ' + (dto.side === 'له' ? 'neg' : dto.side === 'عليه' ? 'pos' : '');
}

// سداد: من الخزينة للحساب (إحنا بندفع له) أو من الحساب للخزينة (بنحصّل منه)
// سداد للحساب = سند صرف من الخزينة للحساب، وتحصيل من الحساب = سند قبض للحساب.
// النافذة بتفتح والحساب محدد مسبقًا، وكل حركة بتاخد رقم سند.
async function acSettle(dir) {
  if (!acState.cur) return;
  const { acc, sub } = acState.cur;
  try {
    const opts = await invoke('voucher_options');
    if (!opts.cash_key && !opts.bank_key) {
      setStatus('أضف خزينة أولاً من تبويب الأصناف والحسابات والخزائن', true);
      return;
    }
    await voucherDialog(dir === 'pay' ? 2 : 1, null, {
      accountKey: 'acc:' + acc + ':' + sub,
      after: async () => {
        await openAccounts();
        acLoad();
      },
    });
  } catch (e) {
    showError(e);
  }
}

el('acc-main').addEventListener('change', () => {
  acState.main = Number(el('acc-main').value) || 0;
  acState.cur = null;
  renderChips();
  acLoad();
});
el('acc-month').addEventListener('change', () => {
  acState.month = el('acc-month').value || acMonthNow();
  acLoad();
});
el('acc-prev').addEventListener('click', () => {
  acState.month = acMonthShift(acState.month || acMonthNow(), -1);
  acFillMonths();
  acLoad();
});
el('acc-next').addEventListener('click', () => {
  acState.month = acMonthShift(acState.month || acMonthNow(), 1);
  acFillMonths();
  acLoad();
});
document.querySelectorAll('input[name="acc-view"]').forEach((r) =>
  r.addEventListener('change', () => {
    acState.mode = r.value;
    acLoad();
  })
);
el('acc-pay').addEventListener('click', () => acSettle('pay'));
el('acc-collect').addEventListener('click', () => acSettle('collect'));
['acc-from', 'acc-to'].forEach((id) =>
  el(id).addEventListener('change', () => {
    if (acState.cur) openAccountStmt(acState.cur.acc, acState.cur.sub);
  })
);
