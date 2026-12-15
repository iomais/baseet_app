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

function settingsRow(buttons) {
  const row = document.createElement('div');
  row.className = 'dialog-actions';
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

  const h = document.createElement('h2');
  h.textContent = 'الإعدادات';
  box.appendChild(h);

  box.appendChild(settingsNote('ملف الأسماء بيصدّر الأصناف والحسابات والخزائن والأشخاص بس، من غير فواتير ولا حركات.'));
  box.append(
    settingsRow([
      settingsButton('تصدير الأسماء', '', () => settingsRun('names_export', false)),
      settingsButton('استيراد الأسماء', '', () => settingsRun('names_import', true)),
    ])
  );

  // ---- تصدير الحصحصة: ملف واحد فيه الخزينة والمخزن والبنك ----
  box.appendChild(
    settingsNote(
      'تصدير الحصحصة: ملف Excel واحد فيه تلات أقسام تحت بعض — حركة الخزينة، تقرير حركة مخزن، والخزينة: البنك. اختار الفترة وبعدها مكان الحفظ.'
    )
  );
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
  const now = new Date();
  const accFrom = dateField('من تاريخ', dayIso(new Date(now.getFullYear(), now.getMonth(), 1)));
  const accTo = dateField('إلى تاريخ', dayIso(now));
  const accFields = document.createElement('div');
  accFields.className = 'inv-fields bk-dates';
  accFields.append(accFrom.fld, accTo.fld);
  box.appendChild(accFields);
  const readDay = (f) => dmyToIso(f.input.value) || f.input.dataset.iso || '';
  box.append(
    settingsRow([
      settingsButton('تصدير الحصحصة', 'primary', async () => {
        try {
          const msg = await invoke('export_account_xlsx', { from: readDay(accFrom), to: readDay(accTo) });
          if (!msg) return; // المستخدم ألغى
          setStatus(msg);
          await openSettings(msg);
        } catch (e) {
          showError(e);
        }
      }),
    ])
  );

  box.appendChild(
    settingsNote('لو عايز تحفظ نسخة بره البرنامج (على فلاشة أو أي ملف تختاره): «نسخة احتياطية»، وللرجوع من ملف زي ده: «استعادة نسخة».')
  );
  box.append(
    settingsRow([
      settingsButton('نسخة احتياطية', '', () => settingsRun('db_export', false)),
      settingsButton('استعادة نسخة', '', () => settingsRun('db_import', true)),
    ])
  );

  box.appendChild(
    settingsNote('الاستيراد من matching: بيقرا ملف hesabat_data.json. أول استيراد بيسجّل رصيد افتتاحي للمخزون والخزائن، وبعد كده الأيام الجديدة بس اللي بتتستورد كفواتير.')
  );
  box.append(
    settingsRow([
      settingsButton('استيراد من matching', '', async () => {
        closeDialog();
        await matchingImport();
      }),
    ])
  );

  box.appendChild(
    settingsNote('التحديث: اختار ملف الحزمة اللي وصلّك. البرنامج بيستبدل الملفات اللي اتغيرت بس، ويقفل ويفتح تاني لوحده.')
  );
  box.append(settingsRow([settingsButton('تحديث البرنامج', '', () => settingsRun('update_run', false))]));

  const ready = !!st[0] && !!st[1];
  box.appendChild(
    settingsNote(
      ready
        ? 'التهيئة مسموحة: الأسماء وقاعدة البيانات اتصدّروا.'
        : 'التهيئة مسموحة بعد تصدير ملف الأسماء ونسخة من قاعدة البيانات.'
    )
  );
  box.append(
    settingsRow([
      settingsButton('تهيئة البرنامج (مسح كل البيانات)', 'danger', () => settingsRun('db_reset', true), !ready),
    ])
  );

  if (message) box.appendChild(settingsNote(message));
  box.append(settingsRow([settingsButton('إغلاق', 'primary', () => closeDialog())]));

  el('backdrop').hidden = false;
}
