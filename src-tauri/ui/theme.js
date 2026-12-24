// الوضع الليلي/الفاتح: زر جنب التراجع في الشريط العلوي.
//
// الاختيار بيتحفظ في ملف الإعدادات (baseet_settings.json) — هو المصدر — وبيتخزن
// كمان نسخة سريعة في localStorage عشان الثيم يتطبق قبل أول رسم للصفحة من غير
// وميض فاتح (السكربت الصغير اللي في <head> بيقراها). أول ما الإعدادات تتقري بعد
// الفتح، لو فيها قيمة مختلفة عن النسخة السريعة، الإعدادات هي اللي تكسب.

const THEME_HINT = 'baseet-theme';

function themeNow() {
  return document.documentElement.dataset.theme === 'dark' ? 'dark' : 'light';
}

function applyTheme(theme) {
  const t = theme === 'dark' ? 'dark' : 'light';
  document.documentElement.dataset.theme = t;
  try {
    localStorage.setItem(THEME_HINT, t);
  } catch (e) {}
  const btn = document.getElementById('theme-toggle');
  if (btn) {
    const label = t === 'dark' ? 'الوضع الفاتح' : 'الوضع الليلي';
    btn.title = label;
    btn.setAttribute('aria-label', label);
    btn.setAttribute('aria-pressed', t === 'dark' ? 'true' : 'false');
  }
}

async function themeInit() {
  // نافذة الدخول بتاخد وضع النظام (فاتح/غامق) وبتتغير معاه، ومش بتكتب في
  // الاختيار المحفوظ — الاختيار ده بتاع البرنامج نفسه، بيتظبط من جواه.
  if (document.documentElement.classList.contains('login-win')) {
    if (window.matchMedia) {
      const mq = window.matchMedia('(prefers-color-scheme: dark)');
      const sync = (dark) => {
        document.documentElement.dataset.theme = dark ? 'dark' : 'light';
      };
      if (mq.addEventListener) {
        mq.addEventListener('change', (e) => sync(e.matches));
      }
      sync(mq.matches);
    }
    return;
  }
  const btn = document.getElementById('theme-toggle');
  if (btn) {
    btn.addEventListener('click', async () => {
      const next = themeNow() === 'dark' ? 'light' : 'dark';
      applyTheme(next); // فوري، قبل أي نداء
      try {
        await invoke('theme_set', { theme: next });
      } catch (e) {}
    });
  }
  // الإعدادات هي المصدر: لو ملف الإعدادات بيقول حاجة غير النسخة السريعة، نمشي عليها
  try {
    const s = await invoke('settings_view');
    if (s && (s.theme === 'dark' || s.theme === 'light')) {
      applyTheme(s.theme);
    } else {
      applyTheme(themeNow());
    }
  } catch (e) {
    applyTheme(themeNow());
  }
}

if (document.readyState === 'loading') {
  document.addEventListener('DOMContentLoaded', themeInit);
} else {
  themeInit();
}
