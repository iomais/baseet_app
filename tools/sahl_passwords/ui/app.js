// واجهة «كلمات مرور سهل»: بترسم اللي القلب بيرجّعه، ومفيش أي منطق بيانات هنا.

const invoke = window.__TAURI__.core.invoke;

const el = (id) => document.getElementById(id);

let view = { folder: "", accounts: [], locked: false, problem: "", ready: false };
let selected = null;

function say(text, kind) {
  const m = el("msg");
  m.textContent = text || "";
  m.className = "msg" + (kind ? " " + kind : "");
}

function drawAccounts() {
  const box = el("accounts");
  box.innerHTML = "";
  if (!view.accounts.length) {
    const d = document.createElement("div");
    d.className = "empty";
    d.textContent = view.problem || "مفيش حسابات";
    box.appendChild(d);
    return;
  }
  view.accounts.forEach((a) => {
    const row = document.createElement("div");
    row.className = "acc" + (a.role === selected ? " sel" : "");

    const radio = document.createElement("span");
    radio.className = "radio";

    const who = document.createElement("span");
    who.className = "who";
    who.textContent = a.label;

    const chip = document.createElement("span");
    chip.className = "chip " + (a.has_password ? "on" : "off");
    chip.textContent = a.has_password ? "عليه كلمة مرور" : "من غير كلمة مرور";

    row.append(radio, who, chip);
    row.addEventListener("click", () => {
      selected = a.role;
      say("");
      drawAccounts();
    });
    box.appendChild(row);
  });
}

// النافذة على قد المحتوى: بنقيس آخر عنصر ظاهر ونضبط الطول عليه،
// والتغيير بيتم بحركة قصيرة بدل ما ينط. ولو الـAPI مش موجود (أو فشل)
// بنسيب الطول اللي في الإعدادات زي ما هو.
let fitAnim = null;
function setWinHeight(h) {
  const T = window.__TAURI__ || {};
  const app = T.window || {};
  if (typeof app.getCurrentWindow !== "function") return;
  const width = Math.round(window.innerWidth) || 560;
  const size = T.dpi && T.dpi.LogicalSize ? new T.dpi.LogicalSize(width, h) : { width, height: h };
  Promise.resolve(app.getCurrentWindow().setSize(size)).catch(() => {});
}

function fitWindow() {
  try {
    const win = document.querySelector(".win");
    if (!win) return;
    const kids = Array.from(win.children).filter((e) => e.offsetHeight > 0);
    if (!kids.length) return;
    const pad = parseFloat(getComputedStyle(win).paddingBottom) || 0;
    const content = Math.ceil(kids[kids.length - 1].getBoundingClientRect().bottom + pad);
    if (!content) return;
    const chrome = Math.max(0, Math.round(window.outerHeight - window.innerHeight));
    const to = content + chrome;
    const from = Math.round(window.innerHeight);
    if (Math.abs(from - to) < 2) return;

    // حركة قصيرة: 180 مللي، بتخفيف في الآخر
    if (fitAnim) cancelAnimationFrame(fitAnim);
    const dur = 180;
    const t0 = performance.now();
    const step = (now) => {
      const p = Math.min(1, (now - t0) / dur);
      const e = 1 - Math.pow(1 - p, 3);
      setWinHeight(Math.round(from + (to - from) * e));
      fitAnim = p < 1 ? requestAnimationFrame(step) : null;
    };
    fitAnim = requestAnimationFrame(step);
  } catch (e) {
    // ضبط الطول رفاهية: لو فشل مايوقفش البرنامج
  }
}

function draw() {
  el("path").textContent = view.folder || "";
  if (!selected || !view.accounts.some((a) => a.role === selected)) {
    selected = view.accounts.length ? view.accounts[0].role : null;
  }
  drawAccounts();
  el("save").disabled = !view.ready || !selected;
  el("scrim").hidden = !view.locked;
  const why = el("why");
  if (why) {
    const reason = view.locked && view.why ? view.why : "";
    why.textContent = reason ? "السبب: " + reason : "";
    why.hidden = !reason;
  }
  if (view.problem && view.ready) say(view.problem, "bad");
  fitWindow();
}

function apply(v) {
  view = v;
  draw();
}

async function refresh() {
  try {
    apply(await invoke("state"));
  } catch (e) {
    say(typeof e === "string" ? e : "تعذّر قراءة البيانات", "bad");
  }
}

// ---------- الأزرار ----------

el("pick").addEventListener("click", async () => {
  say("");
  try {
    apply(await invoke("pick_folder"));
  } catch (e) {
    say(typeof e === "string" ? e : "تعذّر فتح المجلد", "bad");
  }
});

el("save").addEventListener("click", async () => {
  const pw = el("pw").value;
  if (!selected) return;
  if (!pw) {
    say("اكتب كلمة المرور", "bad");
    el("pw").focus();
    return;
  }
  if (pw.length > 6) {
    say("كلمة المرور ٦ خانات كحد أقصى", "bad");
    return;
  }
  if (!/^[A-Za-z0-9]+$/.test(pw)) {
    say("كلمة المرور حروف وأرقام إنجليزي فقط", "bad");
    return;
  }
  el("save").disabled = true;
  try {
    const v = await invoke("set_password", { role: selected, password: pw });
    const label = (v.accounts.find((a) => a.role === selected) || {}).label || "";
    el("pw").value = "";
    apply(v);
    say("اتغيرت كلمة مرور " + label, "ok");
  } catch (e) {
    const text = typeof e === "string" ? e : (e && e.message) || "تعذّر الحفظ";
    say(text, "bad");
    if (text.indexOf("مفتوح") !== -1) {
      el("scrim").hidden = false;
    }
  } finally {
    el("save").disabled = !view.ready || !selected;
  }
});

el("pw").addEventListener("keydown", (e) => {
  if (e.key === "Enter") el("save").click();
});

el("retry").addEventListener("click", refresh);

el("dialog-close").addEventListener("click", () => invoke("app_close"));

el("close").addEventListener("click", () => invoke("app_close"));

// أول ما النافذة تفتح
refresh();
