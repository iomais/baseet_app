// تبويب الذبح: اليومي (إدخال لكل يوم) والسنوي (قراءة فقط بيتجمّع من اليومي).
// نفس منطق برنامج matching: الشهر الحالي في اليومي، وأول ما يخلص بيتحوّل لسطر في السنوي.

const slState = { view: 'daily', month: '', year: 0, daily: null, annual: null };

const SL_MONTHS = ['يناير', 'فبراير', 'مارس', 'أبريل', 'مايو', 'يونيو', 'يوليو', 'أغسطس', 'سبتمبر', 'أكتوبر', 'نوفمبر', 'ديسمبر'];

function slMonthNow() {
  const d = new Date();
  return d.getFullYear() + '-' + String(d.getMonth() + 1).padStart(2, '0');
}
function slMonthShift(k, n) {
  const y = Number(k.slice(0, 4));
  const m = Number(k.slice(5, 7)) - 1 + n;
  const t = y * 12 + m;
  return String(Math.floor(t / 12)).padStart(4, '0') + '-' + String((((t % 12) + 12) % 12) + 1).padStart(2, '0');
}
function slMonthLabel(k) {
  const y = k.slice(0, 4);
  const m = Number(k.slice(5, 7));
  return (SL_MONTHS[m - 1] || '') + ' ' + y;
}
function slDate(iso) {
  const p = String(iso || '').split('-');
  return p.length === 3 ? p[2] + '/' + p[1] + '/' + p[0] : String(iso || '');
}
function slToday() {
  const d = new Date();
  return d.getFullYear() + '-' + String(d.getMonth() + 1).padStart(2, '0') + '-' + String(d.getDate()).padStart(2, '0');
}

function slFillMonths() {
  const sel = el('sl-month');
  if (!slState.month) slState.month = slMonthNow();
  sel.textContent = '';
  const list = [];
  let k = slMonthNow();
  for (let i = 0; i < 24; i++) { list.push(k); k = slMonthShift(k, -1); }
  if (list.indexOf(slState.month) < 0) list.push(slState.month);
  list.forEach((m) => {
    const o = document.createElement('option');
    o.value = m;
    o.textContent = slMonthLabel(m);
    sel.appendChild(o);
  });
  sel.value = slState.month;
}

function slFillYears() {
  const sel = el('sl-year');
  const years = (slState.annual && slState.annual.years) || [];
  const now = new Date().getFullYear();
  if (!slState.year) slState.year = now;
  sel.textContent = '';
  const list = years.slice();
  if (list.indexOf(now) < 0) list.push(now);
  if (list.indexOf(slState.year) < 0) list.push(slState.year);
  list.sort();
  list.forEach((y) => {
    const o = document.createElement('option');
    o.value = String(y);
    o.textContent = String(y);
    sel.appendChild(o);
  });
  sel.value = String(slState.year);
}

async function openSlaughter() {
  slFillMonths();
  if (!el('sl-date').value) el('sl-date').value = slToday();
  await slLoad();
}

async function slLoad() {
  try {
    if (slState.view === 'daily') {
      const dto = await invoke('slaughter_daily', { month: slState.month });
      renderSlaughterDaily(dto);
    } else {
      const dto = await invoke('slaughter_annual', { year: slState.year || new Date().getFullYear() });
      renderSlaughterAnnual(dto);
    }
    setStatus('');
  } catch (e) {
    showError(e);
  }
}

function slNum(v) {
  const td = document.createElement('td');
  td.className = 'c-num';
  td.textContent = v || '';
  return td;
}

function renderSlaughterDaily(dto) {
  slState.daily = dto;
  el('sl-table-daily').hidden = false;
  el('sl-table-annual').hidden = true;
  el('sl-form').hidden = false;
  el('sl-month-fld').hidden = false;
  el('sl-year-fld').hidden = true;
  el('sl-prev').hidden = false;
  el('sl-next').hidden = false;
  el('sl-title').textContent = 'الذبح اليومي — ' + dto.month_label;
  el('sl-summary').textContent = dto.summary;
  el('sl-month').value = dto.month;
  el('sl-prev').disabled = !dto.has_prev;
  el('sl-next').disabled = !dto.has_next;

  const body = el('sl-rows');
  body.textContent = '';
  (dto.rows || []).forEach((r) => {
    const tr = document.createElement('tr');
    tr.className = 'clickable';
    const td = document.createElement('td');
    td.className = 'c-date';
    td.textContent = r.date;
    tr.appendChild(td);
    tr.appendChild(slNum(r.cows_text));
    tr.appendChild(slNum(r.goats_text));
    tr.appendChild(slNum(r.sheep_text));
    const del = document.createElement('td');
    del.className = 'c-del';
    const b = document.createElement('button');
    b.className = 'btn-ghost sl-del';
    b.textContent = '×';
    b.title = 'حذف اليوم';
    b.addEventListener('click', async (ev) => {
      ev.stopPropagation();
      try {
        const d = await invoke('slaughter_delete_day', { date: r.date_iso });
        renderSlaughterDaily(d);
        setStatus('تم حذف يوم ' + r.date);
      } catch (e) {
        showError(e);
      }
    });
    del.appendChild(b);
    tr.appendChild(del);
    tr.addEventListener('click', () => {
      el('sl-date').value = r.date_iso;
      el('sl-cows').value = r.cows_text.replace(/,/g, '');
      el('sl-goats').value = r.goats_text.replace(/,/g, '');
      el('sl-sheep').value = r.sheep_text.replace(/,/g, '');
    });
    body.appendChild(tr);
  });

  const foot = el('sl-foot');
  foot.textContent = '';
  const ftr = document.createElement('tr');
  ftr.className = 'opening';
  const th = document.createElement('td');
  th.textContent = 'الإجمالي';
  ftr.appendChild(th);
  ftr.appendChild(slNum(dto.totals.cows_text));
  ftr.appendChild(slNum(dto.totals.goats_text));
  ftr.appendChild(slNum(dto.totals.sheep_text));
  ftr.appendChild(document.createElement('td'));
  foot.appendChild(ftr);
}

function renderSlaughterAnnual(dto) {
  slState.annual = dto;
  slState.year = dto.year;
  el('sl-table-daily').hidden = true;
  el('sl-table-annual').hidden = false;
  el('sl-form').hidden = true;
  el('sl-month-fld').hidden = true;
  el('sl-year-fld').hidden = false;
  el('sl-prev').hidden = true;
  el('sl-next').hidden = true;
  el('sl-title').textContent = 'الذبح السنوي — ' + dto.year;
  el('sl-summary').textContent = dto.summary;
  slFillYears();

  const body = el('sl-arows');
  body.textContent = '';
  const opening = document.createElement('tr');
  opening.className = 'opening';
  const c0 = document.createElement('td');
  c0.textContent = 'رصيد افتتاحي';
  opening.appendChild(c0);
  opening.appendChild(slNum(dto.opening.cows_text));
  opening.appendChild(slNum(dto.opening.goats_text));
  opening.appendChild(slNum(dto.opening.sheep_text));
  const r0 = document.createElement('td');
  r0.className = 'c-run';
  opening.appendChild(r0);
  const n0 = document.createElement('td');
  n0.className = 'c-notes';
  opening.appendChild(n0);
  body.appendChild(opening);

  (dto.rows || []).forEach((r) => {
    if (r.empty && !r.current) return;
    const tr = document.createElement('tr');
    if (r.current) tr.className = 'sl-current';
    const c1 = document.createElement('td');
    c1.textContent = r.label;
    tr.appendChild(c1);
    tr.appendChild(slNum(r.cows_text));
    tr.appendChild(slNum(r.goats_text));
    tr.appendChild(slNum(r.sheep_text));
    const run = document.createElement('td');
    run.className = 'c-run';
    run.textContent = r.running_text;
    tr.appendChild(run);
    const note = document.createElement('td');
    note.className = 'c-notes';
    note.textContent = r.status;
    tr.appendChild(note);
    body.appendChild(tr);
  });

  const foot = el('sl-afoot');
  foot.textContent = '';
  const ftr = document.createElement('tr');
  ftr.className = 'opening';
  const th = document.createElement('td');
  th.textContent = 'إجمالي السنة (الشهور المقفولة)';
  ftr.appendChild(th);
  ftr.appendChild(slNum(dto.totals.cows_text));
  ftr.appendChild(slNum(dto.totals.goats_text));
  ftr.appendChild(slNum(dto.totals.sheep_text));
  const empty1 = document.createElement('td');
  empty1.className = 'c-run';
  ftr.appendChild(empty1);
  const empty2 = document.createElement('td');
  empty2.className = 'c-notes';
  ftr.appendChild(empty2);
  foot.appendChild(ftr);
}

// ---------- الربط ----------

el('sl-view').addEventListener('change', () => {
  slState.view = el('sl-view').value === 'annual' ? 'annual' : 'daily';
  slLoad();
});
el('sl-month').addEventListener('change', () => {
  slState.month = el('sl-month').value || slMonthNow();
  slLoad();
});
el('sl-prev').addEventListener('click', () => {
  slState.month = slMonthShift(slState.month || slMonthNow(), -1);
  slFillMonths();
  slLoad();
});
el('sl-next').addEventListener('click', () => {
  slState.month = slMonthShift(slState.month || slMonthNow(), 1);
  slFillMonths();
  slLoad();
});
el('sl-year').addEventListener('change', () => {
  slState.year = Number(el('sl-year').value) || new Date().getFullYear();
  slLoad();
});
el('sl-save').addEventListener('click', async () => {
  const date = el('sl-date').value;
  if (!date) {
    showError('اختار التاريخ الأول');
    return;
  }
  const num = (id) => {
    const v = Number(String(el(id).value).replace(/,/g, ''));
    return Number.isFinite(v) ? v : 0;
  };
  try {
    const d = await invoke('slaughter_save_day', { date, cows: num('sl-cows'), goats: num('sl-goats'), sheep: num('sl-sheep') });
    slState.month = date.slice(0, 7);
    slFillMonths();
    renderSlaughterDaily(d);
    el('sl-cows').value = '';
    el('sl-goats').value = '';
    el('sl-sheep').value = '';
    el('sl-date').value = slToday();
    setStatus('تم حفظ ذبح يوم ' + slDate(date));
  } catch (e) {
    showError(e);
  }
});
