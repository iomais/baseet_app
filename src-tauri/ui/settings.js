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
  box.style.transform = '';
  makeWindowDraggable(box, h);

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
    // الخيار محفوظ في ملف الإعدادات: بيتقرا وقت الفتح وبيتحفظ مع كل تغيير
    let buyTouched = false;
    invoke('settings_view')
      .then((st2) => {
        if (!buyTouched && st2) buyBox.checked = !st2.hide_buy;
      })
      .catch(() => {});
    buyBox.addEventListener('change', () => {
      buyTouched = true;
      invoke('settings_set_hide_buy', { hide: !buyBox.checked }).catch(() => {});
    });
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

  // كلمة المرور قصاد تهيئة البرنامج، وتحديث البرنامج لوحده تحت
  const ready = !!st[0] && !!st[1];
  box.append(
    settingsRow(
      [
        settingsButton('كلمة المرور', '', () => openPasswordDialog()),
        settingsButton('تهيئة البرنامج', 'danger', () => settingsRun('db_reset', true), !ready),
      ],
      'eq'
    )
  );
  box.append(settingsRow([settingsButton('تحديث البرنامج', '', () => settingsRun('update_run', false))], 'half'));


  if (message) box.appendChild(settingsNote(message));
  // سطر الإغلاق: زرار «إغلاق» زي ما هو على الشمال، وإصدار البرنامج على يمين نفس السطر.
  // الرقم من البناء نفسه (أمر app_version)، مش مكتوب هنا.
  const verSpan = document.createElement('span');
  verSpan.className = 'dlg-ver';
  verSpan.textContent = 'إصدار البرنامج: ' + (APP_VERSION || '—');
  loadAppVersion().then((v) => {
    if (v) verSpan.textContent = 'إصدار البرنامج: ' + v;
  });
  box.append(
    settingsRow([verSpan, settingsButton('إغلاق', 'primary', () => closeDialog())], 'left ver-row')
  );

  el('backdrop').hidden = false;
}

// ====================== نافذة كلمة المرور ======================
// المدير هو اللي بيفتحها (الإعدادات مقفولة على حساب العرض)، وهو بيعيّن
// كلمة مرور العرض كمان. عشان كده «كلمة المرور الحالية» معناها كلمة مرور المدير.

const PW_EYE_SVG =
  '<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M2.2 12S5.6 5.8 12 5.8 21.8 12 21.8 12 18.4 18.2 12 18.2 2.2 12 2.2 12z"/><circle cx="12" cy="12" r="3"/></svg>';

function pwField(labelText) {
  const fld = document.createElement('label');
  fld.className = 'fld pw-fld';
  const sp = document.createElement('span');
  sp.textContent = labelText;
  const wrap = document.createElement('div');
  wrap.className = 'login-pw';
  const input = document.createElement('input');
  input.type = 'password';
  input.setAttribute('autocomplete', 'off');
  const eye = document.createElement('button');
  eye.type = 'button';
  eye.className = 'login-eye';
  eye.title = 'إظهار كلمة المرور';
  eye.setAttribute('aria-label', 'إظهار كلمة المرور');
  eye.innerHTML = PW_EYE_SVG;
  eye.addEventListener('click', () => {
    input.type = input.type === 'password' ? 'text' : 'password';
    input.focus();
  });
  wrap.append(input, eye);
  fld.append(sp, wrap);
  return { fld, input };
}

function openPasswordDialog() {
  const box = el('dialog');
  box.textContent = '';
  box.className = 'dialog';

  const h = document.createElement('h2');
  h.textContent = 'كلمة المرور';
  box.appendChild(h);
  box.style.transform = '';
  makeWindowDraggable(box, h);

  const accFld = document.createElement('label');
  accFld.className = 'fld';
  const accSp = document.createElement('span');
  accSp.textContent = 'الحساب';
  const acc = document.createElement('select');
  [
    ['admin', 'المدير'],
    ['viewer', 'عرض'],
  ].forEach((pair) => {
    const o = document.createElement('option');
    o.value = pair[0];
    o.textContent = pair[1];
    acc.appendChild(o);
  });
  accFld.append(accSp, acc);
  box.appendChild(accFld);

  const cur = pwField('كلمة المرور الحالية');
  const nw = pwField('كلمة المرور الجديدة');
  const cf = pwField('تأكيد كلمة المرور الجديدة');
  // القواعد على كلمة المرور الجديدة بس: الحالية بتتقبل زي ما هي عشان كلمة
  // المرور القديمة (أي طول) تقدر تتغيّر من غير ما تتقفل بره البرنامج.
  const hint = document.createElement('div');
  hint.className = 'login-hint';
  hint.innerHTML = PW_HINT;
  box.append(cur.fld, nw.fld, cf.fld, hint);
  pwLimit(nw.input, hint);
  pwLimit(cf.input, hint);

  const err = document.createElement('div');
  err.className = 'login-err';
  err.hidden = true;
  box.appendChild(err);

  const say = (text) => {
    err.textContent = text || '';
    err.hidden = !text;
  };

  // حالة الحسابين من القلب: «كلمة المرور الحالية» بتظهر بس لو الحساب عليه واحدة
  let authState = { admin_set: true, admin_ready: true, admin_off: false, viewer_set: false, viewer_ready: false };
  const hasPassword = () =>
    acc.value === 'viewer'
      ? !!authState.viewer_set
      : !!authState.admin_set && !!authState.admin_ready && !authState.admin_off;
  const refresh = () => {
    cur.fld.hidden = !hasPassword();
    cur.input.value = '';
    say('');
  };
  const loadState = async () => {
    try {
      authState = await invoke('auth_state');
    } catch (e) {
      // مقدرناش نقرا الحالة: بنسيب اللي معانا
    }
    refresh();
  };
  acc.addEventListener('change', loadState);
  refresh();
  loadState();

  const save = settingsButton('حفظ', 'primary', async () => {
    say('');
    const has = hasPassword();
    if (has && !cur.input.value) {
      say('اكتب كلمة المرور الحالية');
      cur.input.focus();
      return;
    }
    if (nw.input.value !== cf.input.value) {
      say('كلمتا المرور مش زي بعض');
      cf.input.focus();
      return;
    }
    const clearing = !nw.input.value;
    try {
      await invoke('auth_set_password', {
        account: acc.value,
        current: has ? cur.input.value : '',
        password: nw.input.value,
      });
      closeDialog();
      if (clearing) {
        setStatus(
          acc.value === 'viewer'
            ? 'حساب العرض بقى من غير كلمة مرور'
            : 'اتشالت كلمة مرور المدير — البرنامج هيفتح من غير ما يسأل'
        );
      } else {
        setStatus(acc.value === 'viewer' ? 'تم تعيين كلمة مرور حساب العرض' : 'تم تغيير كلمة مرور المدير');
      }
    } catch (e) {
      say(typeof e === 'string' ? e : (e && e.message) || 'تعذّر الحفظ');
    }
  });
  const cancel = settingsButton('إلغاء', '', () => closeDialog());
  box.append(settingsRow([save, cancel], 'half'));

  el('backdrop').hidden = false;
  cur.input.focus();
}
