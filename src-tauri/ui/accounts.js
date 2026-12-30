// بسيط — تبويب الحسابات: كومبو الحساب الرئيسي + تاجات الحسابات الفرعية + كشف الحساب.
// الحسابات وحساباتها في baseet_core؛ الملف ده عرض وتفاعل فقط.

const acState = { view: null, main: 0, cur: null };

// كل مرة تفتح التاب: الخانتين على تاريخ اليوم (نفس اليوم)، ولو عايز مدى تاني يغيّره بنفسه
function acDefaults() {
  const today = todayIso();
  setDateField('acc-from', today);
  setDateField('acc-to', today);
  linkDateRange('acc-from', 'acc-to');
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

// الحساب الرئيسي عنده حسابات فرعية؟ (السند على الفروع بس، مش على الرئيسي)
function acMainHasSubs(id) {
  const ls = typeof state !== 'undefined' && state.lists && state.lists.accounts ? state.lists.accounts : [];
  const m = ls.find((a) => a.id === id);
  if (m) return Array.isArray(m.subs) && m.subs.length > 0;
  return acSubs().length > 0;
}

// السداد والتحصيل على حساب واحد بس: رئيسي بلا فروع (زي الفرع)، أو فرع محدد.
// «كل الحسابات» والرئيسي اللي له فروع (تاج «الكل») مالهمش سند.
function acVoucherTarget() {
  const cur = acState.cur;
  if (!cur || cur.acc === 0) return null;
  if (cur.sub === 0 && acMainHasSubs(cur.acc)) return null;
  return cur;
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

// تاجات الحسابات: تاج «الكل» + تاج لكل فرع، والضغط على التاج يفلتر الكشف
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
  const subs = acSubs();
  // حساب رئيسي مالوش فروع: مفيش تاجات، والكشف بيعرض حركاته هو
  if (!subs.length) {
    wrap.hidden = true;
    el('acc-chips-empty').hidden = true;
    acState.cur = { acc: acState.main, sub: 0 };
    return;
  }
  wrap.hidden = false;
  el('acc-chips-empty').hidden = true;

  // الحساب المفتوح لازم يكون تابع للحساب الرئيسي المختار؛ غير كده نرجع لـ«الكل»
  const validSub = acState.cur && acState.cur.acc === acState.main && subs.some((r) => r.sub === acState.cur.sub);
  const onAll = !validSub;
  acState.cur = { acc: acState.main, sub: validSub ? acState.cur.sub : 0 };

  const addChip = (label, on, title, pick) => {
    const chip = document.createElement('button');
    chip.type = 'button';
    chip.className = 'tag-chip' + (on ? ' on' : '');
    chip.title = title;
    const name = document.createElement('span');
    name.className = 'tag-name';
    name.textContent = label;
    const sign = document.createElement('span');
    sign.className = 'sign';
    sign.innerHTML = chipSignSvg(on);
    chip.appendChild(name);
    chip.appendChild(sign);
    chip.addEventListener('click', () => {
      if (on) return;
      pick();
      renderChips();
      acLoad();
    });
    wrap.appendChild(chip);
  };

  addChip('الكل', onAll, 'الحساب الرئيسي مع كل فروعه', () => {
    acState.cur = { acc: acState.main, sub: 0 };
  });
  subs.forEach((r) => {
    const on = acState.cur.sub === r.sub;
    addChip(
      r.sub_name,
      on,
      on ? 'الحساب المفتوح حاليًا' : 'اضغط لعرض كشف الحساب',
      () => {
        acState.cur = { acc: r.acc, sub: r.sub };
      }
    );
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
  // السداد والتحصيل بيحصلوا على حساب واحد (رئيسي بلا فروع، أو فرع)، ومش متاحين في «كل الحسابات»
  // ولا على حساب رئيسي له فروع — دي حالة تاج «الكل» (acc = الرئيسي، sub = 0)
  const onOne = !!acVoucherTarget();
  el('acc-pay').disabled = !onOne;
  el('acc-collect').disabled = !onOne;

  const body = el('acc-stmt-rows');
  body.textContent = '';
  dto.rows.forEach((r) => {
    const tr = document.createElement('tr');
    const isOpening = r.inv === -1 && r.tx === -1;
    if (isOpening) tr.className = 'opening';
    const cells = [
      { v: r.date, cls: 'c-date' },
      { v: r.movement, cls: 'c-item', role: 'mov' },
      { v: r.account, cls: 'c-acc2', role: 'acc' },
      { v: r.treasury, cls: 'c-tre' },
      { v: r.notes, cls: 'c-note' },
      { v: r.debit, cls: 'c-num' },
      { v: r.credit, cls: 'c-num' },
      { v: r.balance, cls: 'c-num' + (r.neg ? ' neg' : '') },
    ];
    cells.forEach((c) => {
      const td = document.createElement('td');
      td.textContent = c.v || '';
      td.className = c.cls;
      td.classList.add('pickable');
      td.addEventListener('click', () => {
        body.querySelectorAll('td.picked').forEach((x) => x.classList.remove('picked'));
        body.querySelectorAll('tr.sel-row').forEach((x) => x.classList.remove('sel-row'));
        td.classList.add('picked');
        tr.classList.add('sel-row');
      });
      // نقرتان على خلية «الحساب» تفتح كشف الحساب ده لوحده
      if (c.role === 'acc' && r.acc) {
        td.classList.add('acc-link');
        td.title = 'نقرتان تفتحان كشف الحساب';
        td.addEventListener('dblclick', () => acOpenAccount(r.acc, r.sub || 0));
      } else if (r.tx !== -1) {
        td.title = 'نقرة تحدد الخانة • نقرتان تفتحان الحركة';
        td.addEventListener('dblclick', () => openTxRow(r.tx));
      } else if (typeof r.inv === 'number' && r.inv >= 0) {
        td.title = 'نقرة تحدد الخانة • نقرتان تفتحان الفاتورة';
        td.addEventListener('dblclick', () => openInvoiceAt(r.inv));
      }
      tr.appendChild(td);
    });
    if (r.tx !== -1 || (typeof r.inv === 'number' && r.inv >= 0)) tr.classList.add('clickable');
    body.appendChild(tr);
  });

  el('acc-sum-debit').textContent = dto.debit_total_text || '0';
  el('acc-sum-credit').textContent = dto.credit_total_text || '0';
  el('acc-stmt-side').textContent = dto.side ? 'الرصيد (' + dto.side + ')' : 'الرصيد';
  const total = el('acc-stmt-total');
  total.textContent = dto.balance_text;
  total.className = 'total-value ' + (dto.side === 'له' ? 'neg' : dto.side === 'عليه' ? 'pos' : '');
}

// فتح كشف حساب من عمود «الحساب»: نفس اللي بيحصل لما الكومبو يتغيّر للحساب ده
function acOpenAccount(acc, sub) {
  if (!acc) return;
  acState.main = acc;
  acState.cur = { acc, sub: sub || 0 };
  const sel = el('acc-main');
  if (sel) sel.value = String(acc);
  renderChips();
  acLoad();
}

// سداد: من الخزينة للحساب (إحنا بندفع له) أو من الحساب للخزينة (بنحصّل منه)
// سداد للحساب = سند صرف من الخزينة للحساب، وتحصيل من الحساب = سند قبض للحساب.
// النافذة بتفتح والحساب محدد مسبقًا، وكل حركة بتاخد رقم سند.
async function acSettle(dir) {
  const target = acVoucherTarget();
  if (!target) {
    setStatus(
      acState.main && acMainHasSubs(acState.main)
        ? 'الحساب الرئيسي له فروع — اختر الفرع الذي عليه السند'
        : 'اختر حسابًا أولاً',
      true
    );
    return;
  }
  const { acc, sub } = target;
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
// تصدير كشف الحساب اللي على الشاشة (نفس الأعمدة اللي بتتعرض)
el('acc-export').addEventListener('click', async () => {
  const cur = acState.cur || { acc: 0, sub: 0 };
  try {
    const msg = await invoke('export_account_statement_xlsx', {
      acc: cur.acc || 0,
      sub: cur.sub || 0,
      from: getDateField('acc-from'),
      to: getDateField('acc-to'),
    });
    setStatus(msg || '');
  } catch (e) {
    showError(e);
  }
});
el('acc-pay').addEventListener('click', () => acSettle('pay'));
el('acc-collect').addEventListener('click', () => acSettle('collect'));
['acc-from', 'acc-to'].forEach((id) =>
  bindDateField(id, () => {
    linkDateRange('acc-from', 'acc-to');
    if (acState.cur) openAccountStmt(acState.cur.acc, acState.cur.sub);
  })
);
linkDateRange('acc-from', 'acc-to');
