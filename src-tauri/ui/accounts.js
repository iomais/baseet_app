// سهل — تبويب الحسابات: كومبو الحساب الرئيسي + تاجات الحسابات الفرعية + كشف الحساب.
// الحسابات وحساباتها في sahl_core؛ الملف ده عرض وتفاعل فقط.

const acState = { view: null, main: 0, cur: null };

function acDefaults() {
  const today = new Date();
  const y = today.getFullYear();
  const m = String(today.getMonth() + 1).padStart(2, '0');
  if (!getDateField('acc-from')) setDateField('acc-from', y + '-' + m + '-01');
  if (!getDateField('acc-to')) setDateField('acc-to', y + '-' + m + '-' + String(today.getDate()).padStart(2, '0'));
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
  // زي فلتر الخزائن: «كل الحسابات» أول اختيار، وهو الافتراضي لما الشاشة تفتح
  const allOpt = document.createElement('option');
  allOpt.value = '0';
  allOpt.textContent = 'كل الحسابات';
  sel.appendChild(allOpt);
  mains.forEach((m) => {
    const o = document.createElement('option');
    o.value = String(m.id);
    o.textContent = m.name;
    sel.appendChild(o);
  });
  if (acState.main !== 0 && !mains.some((m) => m.id === acState.main)) {
    acState.main = 0;
    acState.cur = null;
  }
  sel.value = String(acState.main);
  sel.disabled = mains.length === 0;
  renderChips();
  acLoad();
}

// تاجات الحسابات الفرعية بشكل TagChip: + في غير المختار، × في المختار، والاسم في وسط التاج
function renderChips() {
  const wrap = el('acc-chips');
  wrap.textContent = '';
  // «كل الحسابات»: مفيش تاجات ولا حساب مفتوح — الكشف بيجمع الكل
  if (acState.main === 0) {
    wrap.hidden = true;
    el('acc-chips-empty').hidden = true;
    acState.cur = { acc: 0, sub: 0 };
    return;
  }
  wrap.hidden = false;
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
    chip.title = on ? 'الحساب المفتوح حاليًا' : 'اضغط لعرض كشف الحساب';
    const name = document.createElement('span');
    name.className = 'tag-name';
    name.textContent = r.sub_name;
    const sign = document.createElement('span');
    sign.className = 'sign';
    sign.innerHTML = chipSignSvg(on);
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

function acLoad() {
  if (!acState.cur) {
    clearAccountStmt();
    return;
  }
  openAccountStmt(acState.cur.acc, acState.cur.sub);
}

function clearAccountStmt() {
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
  const from = getDateField('acc-from');
  const to = getDateField('acc-to');
  try {
    const dto = await invoke('account_statement', { acc, sub, from, to });
    renderAccountStmt(dto);
    setStatus('');
  } catch (e) {
    showError(e);
  }
}

function renderAccountStmt(dto) {
  setDateField('acc-from', dto.from);
  setDateField('acc-to', dto.to);
  el('acc-stmt-title').textContent = 'كشف حساب: ' + dto.title;
  // السداد والتحصيل بيحصلوا على حساب فرعي واحد، فمش متاحين في «كل الحسابات»
  const onAll = !!(acState.cur && acState.cur.acc === 0);
  el('acc-pay').disabled = onAll;
  el('acc-collect').disabled = onAll;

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
      tr.title = 'نقرة تحدد الخانة • نقرتان تفتحان الحركة';
      tr.addEventListener('dblclick', () => openTxRow(r.tx));
    } else if (typeof r.inv === 'number' && r.inv >= 0) {
      tr.classList.add('clickable');
      tr.title = 'نقرة تحدد الخانة • نقرتان تفتحان الفاتورة';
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
el('acc-pay').addEventListener('click', () => acSettle('pay'));
el('acc-collect').addEventListener('click', () => acSettle('collect'));
['acc-from', 'acc-to'].forEach((id) =>
  bindDateField(id, () => {
    if (acState.cur) openAccountStmt(acState.cur.acc, acState.cur.sub);
  })
);
