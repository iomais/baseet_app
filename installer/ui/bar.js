// هايلايت واحد يتحرك بين أزرار النافذة بدل خلفية منفصلة لكل زر.
(function () {
  var bar = document.querySelector('.bar');
  if (!bar) return;
  var hl = bar.querySelector('.hl');
  if (!hl) return;

  var buttons = Array.prototype.slice.call(bar.querySelectorAll('.wbtn'));

  function kindOf(btn) {
    if (btn.classList.contains('close')) return 'close';
    if (btn.classList.contains('max')) return 'max';
    if (btn.classList.contains('min')) return 'min';
    return '';
  }

  function place(btn) {
    hl.style.transform = 'translate(' + btn.offsetLeft + 'px, ' + btn.offsetTop + 'px)';
  }

  function show(btn) {
    var kind = kindOf(btn);
    if (!kind || btn.disabled) return;
    place(btn);
    hl.className = 'hl ' + kind + ' on';
  }

  function hide() {
    hl.classList.remove('on');
  }

  // البداية عند زر الإغلاق من غير حركة، عشان أول ظهور ما يبدأش من بره الأزرار.
  var start = bar.querySelector('.wbtn.close');
  if (start) {
    hl.style.transition = 'none';
    place(start);
    void hl.offsetWidth;
    hl.style.transition = '';
  }

  buttons.forEach(function (btn) {
    btn.addEventListener('mouseenter', function () { show(btn); });
    btn.addEventListener('focus', function () { show(btn); });
    btn.addEventListener('blur', hide);
  });

  bar.addEventListener('mouseleave', hide);
})();
