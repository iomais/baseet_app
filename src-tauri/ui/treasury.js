// سهل — التبويب الثالث: الخزينة (كشف الحركة).
// الحسابات في sahl_core؛ الملف ده عرض وتفاعل فقط.

const stState = { dto: null, lists: null };

function stFill() {
  const sel = el('st-treasury');
  const keep = sel.value;
  sel.textContent = '';
  const all = document.createElement('option');
  all.value = '0';
  all.textContent = 'كل الخزائن';
  sel.appendChild(all);
  (stState.lists.treasuries || []).forEach((t) => {
    const o = document.createElement('option');
    o.value = String(t.id);
    o.textContent = t.name;
    sel.appendChild(o);
  });
  if (keep) sel.value = keep;
}

function stDefaults() {
  const today = new Date();
  const y = today.getFullYear();
  const m = String(today.getMonth() + 1).padStart(2, '0');
  const d = String(today.getDate()).padStart(2, '0');
  if (!getDateField('st-from')) setDateField('st-from', y + '-' + m + '-01');
  if (!getDateField('st-to')) setDateField('st-to', y + '-' + m + '-' + d);
}

async function openTreasury() {
  try {
    await freshLists(); // حسابات وخزائن محدّثة كل مرة
    stFill();
    stDefaults();
    await loadStatement();
  } catch (e) {
    showError(e);
  }
}

async function loadStatement() {
  const tid = Number(el('st-treasury').value || 0);
  const from = getDateField('st-from');
  const to = getDateField('st-to');
  try {
    const dto = await invoke('statement', { tid, from, to });
    renderStatement(dto);
    setStatus('');
  } catch (e) {
    showError(e);
  }
}

function renderStatement(dto) {
  stState.dto = dto;
  setDateField('st-from', dto.from);
  setDateField('st-to', dto.to);
  // سطر واحد تحت الجدول على الشمال: عدد الحركات | الرصيد الختامي
  // الرقم في عنصر LTR معزول عشان السالب يظهر صح (-36,450)
  const foot = el('st-foot');
  if (foot) {
    foot.textContent = '';
    const count = (dto.rows || []).filter((r) => !(r.inv === -1 && r.tx === -1)).length;
    const parts = String(dto.summary || '').split('الرصيد الختامي:');
    const label = document.createElement('span');
    label.textContent = 'عدد الحركات: ' + count + '   |   الرصيد الختامي: ';
    const num = document.createElement('bdi');
    num.setAttribute('dir', 'ltr');
    const balText = (parts[1] || '').trim() || '0';
    num.textContent = balText;
    num.className = balText.indexOf('-') === 0 ? 'neg' : '';
    foot.append(label, num);
  }
  const body = el('st-rows');
  body.textContent = '';
  dto.rows.forEach((r) => {
    const tr = document.createElement('tr');
    const isOpening = r.inv === -1 && r.tx === -1;
    if (isOpening) tr.className = 'opening';
    const cells = [String(r.serial), r.movement, r.date, r.income, r.outgo, r.balance, r.account, r.notes];
    cells.forEach((value, i) => {
      const td = document.createElement('td');
      td.textContent = value || '';
      if (i === 0 || (i >= 3 && i <= 5)) {
        td.className = 'c-num';
        if (String(value || '').indexOf('-') >= 0) td.className = 'c-num neg';
      }
      else if (i === 1) td.className = 'c-item';
      else if (i === 2) td.className = 'c-date';
      else if (i === 6) td.className = 'c-acc';
      else if (i === 7) td.className = 'c-notes';
      // التحديد زي حركة المخزن: السطر أزرق فاتح والخانة اللي اتحددت أزرق أغمق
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
    } else if (typeof r.inv === 'number' && r.inv >= 0 && typeof openInvoiceAt === 'function') {
      // ضغطة واحدة تحدد الخانة، وضغطتان تفتحان الفاتورة المرتبطة بالحركة
      tr.classList.add('clickable');
      tr.title = 'نقرة تحدد الخانة • نقرتان تفتحان الفاتورة';
      tr.addEventListener('dblclick', () => openInvoiceAt(r.inv));
    }
    body.appendChild(tr);
  });
  el('st-empty').hidden = dto.rows.length > 1;
}

el('st-show').addEventListener('click', loadStatement);
el('st-export').addEventListener('click', async () => {
  try {
    const msg = await invoke('export_statement_xlsx', {
      tid: Number(el('st-treasury').value || 0),
      from: getDateField('st-from'),
      to: getDateField('st-to'),
    });
    setStatus(msg || '');
  } catch (e) {
    showError(e);
  }
});
el('st-treasury').addEventListener('change', loadStatement);
['st-from', 'st-to'].forEach((id) => bindDateField(id, loadStatement));

// ====================== حركات الخزينة ======================

function txFieldSelect(labelText, options, value) {
  const wrap = document.createElement('div');
  wrap.className = 'field';
  const label = document.createElement('label');
  label.textContent = labelText;
  const sel = document.createElement('select');
  options.forEach((o) => {
    const opt = document.createElement('option');
    opt.value = o.key;
    opt.textContent = o.text;
    sel.appendChild(opt);
  });
  if (value) sel.value = value;
  wrap.append(label, sel);
  return { wrap, input: sel };
}

async function openTxRow(no) {
  try {
    const d = await invoke('tx_detail', { no });
    if (!d) return setStatus('الحركة غير موجودة', true);
    if (d.kind === 'add') await txAddDialog(d);
    else if (d.kind === 'receipt' || d.kind === 'payment') {
      const v = await invoke('voucher_detail', { no });
      await voucherDialog(d.kind === 'receipt' ? 1 : 2, v);
    } else await txTransferDialog(d);
  } catch (e) {
    showError(e);
  }
}

async function txAddDialog(existing) {
  const def = existing || (await invoke('tx_defaults'));
  const { box, err, actions } = dialogShell(existing ? 'تعديل إضافة للبنك' : 'إضافة مبلغ للبنك');
  const date = dateField('التاريخ', existing ? existing.date : def.date);
  const amount = field('المبلغ', existing ? existing.amount_text : '');
  const notes = field('ملاحظات', existing ? existing.notes : '');
  const note = document.createElement('div');
  note.className = 'dialog-note';
  note.textContent = 'تُضاف إلى «' + (def.bank || 'خزينة البنك') + '»';
  const frag = document.createDocumentFragment();
  frag.append(date.wrap, amount.wrap, notes.wrap, note);
  box.insertBefore(frag, err.nextSibling);

  const doDelete = async () => {
    if (!existing) return;
    if (!confirm('حذف الحركة؟')) return;
    try {
      await invoke('tx_delete', { no: existing.no });
      closeDialog();
      await loadStatement();
      setStatus('تم حذف الحركة');
    } catch (e) {
      err.textContent = typeof e === 'string' ? e : e.message;
    }
  };

  if (existing) actions.append(button('حذف الحركة', 'danger', doDelete));
  actions.append(
    button('إلغاء', '', closeDialog),
    button('حفظ', 'primary', async () => {
      try {
        const msg = await invoke('tx_save_add', {
          cur: existing ? existing.no : null,
          date: isoOf(date.input),
          amount: amount.input.value,
          notes: notes.input.value,
        });
        closeDialog();
        await loadStatement();
        setStatus(msg);
      } catch (e) {
        err.textContent = typeof e === 'string' ? e : e.message;
      }
    })
  );
  amount.input.focus();
}

async function txTransferDialog(existing, preset) {
  const [options, def] = await Promise.all([invoke('tx_options'), invoke('tx_defaults')]);
  const { box, err, actions } = dialogShell(existing ? 'تعديل تحويل' : 'تحويل');
  const from = txFieldSelect(
    'من',
    options,
    existing ? existing.from_key : (preset && preset.fromKey) || (options[0] && options[0].key)
  );
  const to = txFieldSelect(
    'إلى',
    options,
    existing ? existing.to_key : (preset && preset.toKey) || (options[1] && options[1].key)
  );
  const date = dateField('التاريخ', existing ? existing.date : def.date);
  const amount = field('المبلغ', existing ? existing.amount_text : '');
  const notes = field('ملاحظات', existing ? existing.notes : '');
  const frag = document.createDocumentFragment();
  frag.append(from.wrap, to.wrap, date.wrap, amount.wrap, notes.wrap);
  box.insertBefore(frag, err.nextSibling);

  if (existing) {
    actions.append(
      button('حذف الحركة', 'danger', async () => {
        if (!confirm('حذف الحركة؟')) return;
        try {
          await invoke('tx_delete', { no: existing.no });
          closeDialog();
          await loadStatement();
          setStatus('تم حذف الحركة');
        } catch (e) {
          err.textContent = typeof e === 'string' ? e : e.message;
        }
      })
    );
  }
  actions.append(
    button('إلغاء', '', closeDialog),
    button('حفظ', 'primary', async () => {
      try {
        const msg = await invoke('tx_save_transfer', {
          cur: existing ? existing.no : null,
          from: from.input.value,
          to: to.input.value,
          date: isoOf(date.input),
          amount: amount.input.value,
          notes: notes.input.value,
        });
        closeDialog();
        await loadStatement();
        if (preset && typeof preset.after === 'function') await preset.after();
        setStatus(msg);
      } catch (e) {
        err.textContent = typeof e === 'string' ? e : e.message;
      }
    })
  );
  amount.input.focus();
}

el('tx-add').addEventListener('click', () => txAddDialog(null).catch(showError));
el('tx-transfer').addEventListener('click', () => txTransferDialog(null).catch(showError));



// ====================== سند قبض / سند صرف ======================
// سند قبض: مبلغ داخل الخزينة من حساب (العميل بيدفع).
// سند صرف: مبلغ خارج من الخزينة لحساب (بنسدد للمورد أو مصروف).

const VOUCHER_ROLE = { customer: 'عميل', supplier: 'مورد', other: 'حساب' };

// اختيار نقدي / بنك جوه نافذة السند
function voucherRadio(labelText, options, value) {
  const wrap = document.createElement('div');
  wrap.className = 'field';
  const label = document.createElement('label');
  label.textContent = labelText;
  const radios = document.createElement('div');
  radios.className = 'radios';
  options.forEach((o) => {
    const l = document.createElement('label');
    const r = document.createElement('input');
    r.type = 'radio';
    r.name = 'v-cash';
    r.value = o.value;
    r.checked = o.value === value;
    if (o.disabled) r.disabled = true;
    const sp = document.createElement('span');
    sp.textContent = o.text;
    l.append(r, sp);
    radios.appendChild(l);
  });
  wrap.append(label, radios);
  return {
    wrap,
    value: () => {
      const r = radios.querySelector('input:checked');
      return r ? r.value : '';
    },
  };
}

async function voucherDialog(vkind, existing, preset) {
  const [opts, def] = await Promise.all([invoke('voucher_options'), invoke('tx_defaults')]);
  const receipt = vkind === 1;
  const kindWord = receipt ? 'قبض' : 'صرف';
  const { box, err, actions } = dialogShell(
    existing ? 'تعديل سند ' + kindWord : 'سند ' + kindWord
  );

  // رقم السند (تلقائي، وثابت عند التعديل)
  const noLine = document.createElement('div');
  noLine.className = 'dialog-note';
  noLine.textContent = 'رقم السند: ' + (existing ? existing.vno_text : String(receipt ? opts.next_receipt : opts.next_payment));

  const accOptions = (opts.accounts || []).map((a) => ({
    key: a.key,
    text: a.text + ' — ' + (VOUCHER_ROLE[a.role] || 'حساب'),
  }));
  const acc = txFieldSelect(
    'الحساب',
    accOptions,
    existing ? existing.account_key : ((preset && preset.accountKey) || (accOptions[0] && accOptions[0].key))
  );
  const date = dateField('التاريخ', existing ? existing.date : def.date);
  const amount = field('المبلغ', existing ? existing.amount_text : '');
  const notes = field('البيان', existing ? existing.notes : '');
  const useBank = !!existing && !!opts.bank_key && existing.treasury_key === opts.bank_key;
  const cash = voucherRadio(
    'الدفع',
    [
      { value: 'cash', text: 'نقدي', disabled: !opts.cash_key },
      { value: 'bank', text: 'بنك', disabled: !opts.bank_key },
    ],
    useBank ? 'bank' : 'cash'
  );
  const cashNote = document.createElement('div');
  cashNote.className = 'dialog-note';
  cashNote.textContent =
    'نقدي = ' + (opts.cash_key ? 'درج النقدية' : 'غير موجود') +
    ' • بنك = ' + (opts.bank_key ? 'خزينة البنك' : 'غير موجود');

  const effect = document.createElement('div');
  effect.className = 'dialog-note';
  effect.textContent = receipt
    ? 'سند قبض: الخزينة تزيد بالمبلغ، ورصيد الحساب يقلّ بنفس المبلغ (سداد من العميل)'
    : 'سند صرف: الخزينة تنقص بالمبلغ، ورصيد الحساب يتسدّد بنفس المبلغ';

  const frag = document.createDocumentFragment();
  frag.append(noLine, date.wrap, acc.wrap, amount.wrap, notes.wrap, cash.wrap, cashNote, effect);
  box.insertBefore(frag, err.nextSibling);

  const treasuryKey = () => (cash.value() === 'bank' ? opts.bank_key : opts.cash_key);

  if (existing) {
    actions.append(
      button('حذف السند', 'danger', async () => {
        const ok = await confirmDialog('حذف سند ' + kindWord, 'سيُحذف السند وأثره على الخزينة ورصيد الحساب. هل أنت متأكد؟', 'حذف');
        if (!ok) return;
        try {
          await invoke('tx_delete', { no: existing.no });
          closeDialog();
          await loadStatement();
          setStatus('تم حذف سند ' + kindWord);
        } catch (e) {
          err.textContent = typeof e === 'string' ? e : e.message;
        }
      })
    );
  }
  actions.append(
    button('إلغاء', '', closeDialog),
    button('حفظ', 'primary', async () => {
      try {
        const msg = await invoke('voucher_save', {
          cur: existing ? existing.no : null,
          vkind: vkind,
          date: isoOf(date.input),
          account: acc.input.value,
          treasury: treasuryKey(),
          amount: amount.input.value,
          notes: notes.input.value,
        });
        closeDialog();
        await loadStatement();
        if (preset && typeof preset.after === 'function') await preset.after();
        setStatus(msg);
      } catch (e) {
        err.textContent = typeof e === 'string' ? e : e.message;
      }
    })
  );
  amount.input.focus();
}

el('v-receipt').addEventListener('click', () => voucherDialog(1, null).catch(showError));
el('v-payment').addEventListener('click', () => voucherDialog(2, null).catch(showError));

// عرض حركات صنف واحد جوه تبويب الخزينة (النقطة ١٢)
function showItemMoves(dto) {
  document.querySelectorAll('.tab').forEach((b) => {
    if (b.dataset.tab !== undefined) b.classList.toggle('active', b.dataset.tab === '2');
  });
  el('columns').hidden = true;
  el('view-invoice').hidden = true;
  el('view-treasury').hidden = false;
  el('view-stock').hidden = true;
  el('view-recon').hidden = true;
  el('view-accounts').hidden = true;
  el('st-treasury').value = String(dto.tid);
  renderStatement(dto);
  el('hint').textContent =
    'هذه حركات الفواتير التي كوّنت الرقم • اضغط على أي سطر لفتح الفاتورة نفسها • «عرض» يعيدك إلى كشف الخزينة';
  setStatus('');
}
