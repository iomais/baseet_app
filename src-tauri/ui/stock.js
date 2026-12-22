// بسيط — التبويب الرابع: حركة المخزن.
// الحسابات في baseet_core؛ الملف ده عرض وتفاعل فقط.

const skState = { dto: null };

function skDefaults() {
  const today = new Date();
  const y = today.getFullYear();
  const m = String(today.getMonth() + 1).padStart(2, '0');
  const d = String(today.getDate()).padStart(2, '0');
  if (!getDateField('sk-from')) setDateField('sk-from', y + '-' + m + '-01');
  if (!getDateField('sk-to')) setDateField('sk-to', y + '-' + m + '-' + d);
}

async function openStock() {
  skDefaults();
  await loadStock();
}

async function loadStock() {
  try {
    const dto = await invoke('stock_view', { from: getDateField('sk-from'), to: getDateField('sk-to') });
    renderStock(dto);
    setStatus('');
  } catch (e) {
    showError(e);
  }
}

function renderStock(dto) {
  skState.dto = dto;
  setDateField('sk-from', dto.from);
  setDateField('sk-to', dto.to);
  el('sk-summary').textContent = dto.summary || '';
  const body = el('sk-rows');
  body.textContent = '';
  dto.rows.forEach((r, i) => {
    const tr = document.createElement('tr');
    const cells = [String(i + 1), r.name, r.opening, r.sales, r.purchases, r.balance];
    cells.forEach((value, k) => {
      const td = document.createElement('td');
      td.textContent = value || '0';
      if (k === 0 || k >= 2) td.className = 'c-num';
      if (k === 1) td.className = 'c-item';
      if (String(value || '').indexOf('-') >= 0) td.className += ' neg';
      // ضغطة واحدة تحدد السطر كله والخانة اللي ضغطت عليها (زي النسخة القديمة)
      td.classList.add('pickable');
      td.addEventListener('click', () => {
        body.querySelectorAll('td.picked').forEach((x) => x.classList.remove('picked'));
        body.querySelectorAll('tr.sel-row').forEach((x) => x.classList.remove('sel-row'));
        td.classList.add('picked');
        tr.classList.add('sel-row');
      });
      if (k === 3 || k === 4) {
        // ضغطتين على رقم البيع أو الشراء تعرض الحركات اللي كوّنت الرقم
        td.title = 'نقرة تحدد الخانة • نقرتان تعرضان حركات الفواتير';
        td.addEventListener('dblclick', () => drillItem(r.uid, k === 3 ? 1 : 0));
      }
      tr.appendChild(td);
    });
    body.appendChild(tr);
  });
  el('sk-empty').hidden = dto.rows.length > 0;
}

el('sk-show').addEventListener('click', loadStock);
el('sk-export').addEventListener('click', async () => {
  try {
    const msg = await invoke('export_stock_xlsx', {
      from: getDateField('sk-from'),
      to: getDateField('sk-to'),
    });
    setStatus(msg || '');
  } catch (e) {
    showError(e);
  }
});
['sk-from', 'sk-to'].forEach((id) =>
  bindDateField(id, () => {
    linkDateRange('sk-from', 'sk-to');
    loadStock();
  })
);
linkDateRange('sk-from', 'sk-to');


// كشف حركات الفواتير اللي كوّنت رقم البيع أو الشراء (النقطة ١٢)
async function drillItem(item, dir) {
  try {
    const dto = await invoke('item_statement', {
      item,
      dir,
      from: getDateField('sk-from'),
      to: getDateField('sk-to'),
    });
    showItemMoves(dto);
  } catch (e) {
    showError(e);
  }
}
