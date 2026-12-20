(function () {
  function isDark() {
    var html = document.documentElement;
    return (
      html.classList.contains("coal") ||
      html.classList.contains("navy") ||
      html.classList.contains("ayu") ||
      html.classList.contains("dark")
    );
  }

  function sync() {
    var theme = isDark() ? "dark" : "light";
    document.querySelectorAll('iframe[src*="/demo/"]').forEach(function (frame) {
      try {
        if (frame.dataset.sampleBase === undefined) {
          var original = new URL(frame.getAttribute("src"), window.location.href);
          original.searchParams.delete("theme");
          frame.dataset.sampleBase = original.toString();
        }
        var url = new URL(frame.dataset.sampleBase);
        url.searchParams.set("theme", theme);
        frame.setAttribute("src", url.toString());
      } catch (_error) {
        // Leave the iframe untouched if its URL cannot be parsed.
      }
    });
  }

  window.addEventListener("DOMContentLoaded", sync);
  new MutationObserver(sync).observe(document.documentElement, {
    attributes: true,
    attributeFilter: ["class"],
  });
})();
