// سهل — نافذة الإعدادات: ملف الأسماء، النسخ الاحتياطي، تحديث البرنامج، والتهيئة.
// كل الحسابات في sahl_core؛ الملف ده عرض وتفاعل فقط.

async function settingsRun(cmd, reload, args) {
  try {
    const msg = await invoke(cmd, args || {});
    if (!msg) return; // المستخدم ألغى
    if (reload) await reloadAll();
    setStatus(msg);
    await openSettings(msg);
  } catch (e) {
    showError(e);
    closeDialog();
  }
}

function settingsButton(label, cls, onClick, disabled) {
  const b = document.createElement('button');
  b.type = 'button';
  b.textContent = label;
  if (cls) b.className = cls;
  if (disabled) b.disabled = true;
  else b.addEventListener('click', onClick);
  return b;
}

// eq = الأزرار في السطر بنفس المقاس (نص العرض كل واحد)، half = زرار واحد بنفس مقاس أزرار الجدول
function settingsRow(buttons, mode) {
  const row = document.createElement('div');
  row.className = 'dialog-actions' + (mode ? ' ' + mode : '');
  buttons.forEach((b) => row.appendChild(b));
  return row;
}

function settingsNote(text) {
  const p = document.createElement('p');
  p.className = 'dlg-note';
  p.textContent = text;
  return p;
}

async function openSettings(message) {
  let st = [false, false];
  try {
    st = await invoke('reset_state');
  } catch (e) {
    showError(e);
  }
  const box = el('dialog');
  box.textContent = '';
  // #dialog عنصر واحد مشترك: من غير التصفير ده نافذة الإعدادات بتورث كلاس «wide»
  // من آخر نافذة استيراد اتفتحت، فتطلع بعرض الشاشة بدل عرضها الصغير.
  box.className = 'dialog';

  const h = document.createElement('h2');
  h.textContent = 'الإعدادات';
  box.appendChild(h);

  box.append(
    settingsRow(
      [
        settingsButton('تصدير الأسماء', '', () => settingsRun('names_export', false)),
        settingsButton('استيراد الأسماء', '', () => settingsRun('names_import', true)),
      ],
      'eq'
    )
  );

  box.append(
    settingsRow(
      [
        settingsButton('نسخة احتياطية', '', () => settingsRun('db_export', false)),
        settingsButton('استعادة نسخة', '', () => settingsRun('db_import', true)),
      ],
      'eq'
    )
  );

  // سطر الاستيراد ومعاه زرار التصدير على شماله
  const importRow = settingsRow(
    [
      settingsButton('استيراد ملف حسابات خارجي', '', async () => {
        closeDialog();
        await matchingImport();
      }),
      settingsButton('تصدير الحصحصة', '', () => toggleExport()),
    ],
    'half'
  );
  box.appendChild(importRow);

  // خانات التاريخ: بنمسك العناصر نفسها (مش بالـ id) عشان مايحصلش لبس لو النافذة اتبنت تاني
  const dateField = (labelText, iso) => {
    const fld = document.createElement('label');
    fld.className = 'fld w-sm';
    const sp = document.createElement('span');
    sp.textContent = labelText;
    const input = document.createElement('input');
    input.type = 'text';
    input.inputMode = 'numeric';
    input.maxLength = 10;
    input.placeholder = 'يوم/شهر/سنة';
    input.value = isoToDmy(iso);
    input.dataset.iso = iso;
    input.addEventListener('blur', () => {
      const v = dmyToIso(input.value);
      if (v) {
        input.value = isoToDmy(v);
        input.dataset.iso = v;
      }
    });
    input.addEventListener('change', () => {
      const v = dmyToIso(input.value);
      if (v) input.dataset.iso = v;
    });
    fld.append(sp, input);
    attachDatePicker(input); // بعد ما الخانة تبقى جوه الصفحة، عشان زرار التقويم يظهر جنبها
    return { fld, input };
  };
  const dayIso = (d) =>
    d.getFullYear() + '-' + String(d.getMonth() + 1).padStart(2, '0') + '-' + String(d.getDate()).padStart(2, '0');
  const readDay = (f) => dmyToIso(f.input.value) || f.input.dataset.iso || '';

  // قسم التصدير: بيتفتح تحت سطر الاستيراد في نص النافذة، بحركة في الطول والشفافية.
  // النافذة بتطول وتقصر معاه لأن طولها بيتبع محتواها، فمفيش حركة تانية مستقلة.
  let exportBox = null;
  const openExport = () => {
    const now = new Date();
    const accFrom = dateField('من تاريخ', dayIso(new Date(now.getFullYear(), now.getMonth(), 1)));
    const accTo = dateField('إلى تاريخ', dayIso(now));
    const accFields = document.createElement('div');
    accFields.className = 'inv-fields bk-dates';
    accFields.append(accFrom.fld, accTo.fld);
    // خيار إظهار صفوف «بيع» في قسم حركة الخزينة (متعلّم افتراضيًا = الشكل المعتاد)
    const buyLabel = document.createElement('label');
    buyLabel.className = 'bk-check';
    const buyBox = document.createElement('input');
    buyBox.type = 'checkbox';
    buyBox.id = 'acc-show-buy';
    buyBox.checked = true;
    const buyTxt = document.createElement('span');
    buyTxt.textContent = 'إظهار صفوف «بيع» في حركة الخزينة داخل الملف';
    buyLabel.append(buyBox, buyTxt);
    const goBtn = settingsButton('تصدير', 'primary', async () => {
      try {
        const msg = await invoke('export_account_xlsx', {
          from: readDay(accFrom),
          to: readDay(accTo),
          hideBuy: !buyBox.checked,
        });
        if (!msg) return; // المستخدم ألغى
        setStatus(msg);
        await openSettings(msg);
      } catch (e) {
        showError(e);
      }
    });
    exportBox = document.createElement('div');
    exportBox.className = 'bk-export';
    exportBox.append(accFields, buyLabel, settingsRow([goBtn], 'half'));
    exportBox.style.height = '0px';
    exportBox.style.opacity = '0';
    importRow.after(exportBox);
    void exportBox.offsetHeight; // نثبّت طول الصفر قبل ما نبدأ الحركة
    const full = exportBox.scrollHeight;
    exportBox.style.transition = 'height .18s ease-out, opacity .18s ease-out';
    exportBox.style.height = full + 'px';
    exportBox.style.opacity = '1';
    exportBox.addEventListener(
      'transitionend',
      () => {
        exportBox.style.transition = '';
        exportBox.style.height = 'auto';
      },
      { once: true }
    );
  };
  const closeExport = () => {
    const b = exportBox;
    if (!b) return;
    exportBox = null;
    b.style.transition = 'height .15s ease-in, opacity .15s ease-in';
    b.style.height = b.offsetHeight + 'px';
    void b.offsetHeight;
    b.style.height = '0px';
    b.style.opacity = '0';
    b.addEventListener('transitionend', () => b.remove(), { once: true });
  };
  const toggleExport = () => (exportBox ? closeExport() : openExport());

  const ready = !!st[0] && !!st[1];
  box.append(
    settingsRow(
      [
        settingsButton('تحديث البرنامج', '', () => settingsRun('update_run', false)),
        settingsButton('تهيئة البرنامج', 'danger', () => settingsRun('db_reset', true), !ready),
      ],
      'eq'
    )
  );

  if (message) box.appendChild(settingsNote(message));
  // إغلاق تحت في سطر لوحده على الشمال
  box.append(settingsRow([settingsButton('إغلاق', 'primary', () => closeDialog())], 'left'));

  el('backdrop').hidden = false;
}
