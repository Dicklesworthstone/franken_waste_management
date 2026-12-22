/* The current symlink can change while this tab is in memory. Inspect one inert local style rule.
   A matching marker only detects selection drift. The separate receipt and CLI verify actual bytes. */
(() => {
  "use strict";
  const expected = "__SELECTION__";
  const host = document.documentElement;
  host.dataset.selection = expected;
  if (!location.pathname.includes("/current/") || location.pathname.split("/").at(-2)!=="current") return;
  let checking = false, retired = false, serial = 0, interval;
  const token = () => Date.now()+"-"+(++serial);

  function stale(changed) {
    retired = true;
    pause();
    window.removeEventListener("pageshow",resume);
    window.removeEventListener("pagehide",pause);
    host.dataset.selectionState = "reopen";
    const status = document.getElementById("edition") || document.getElementById("stamp");
    if (status) status.textContent = "REOPEN";
    document.title = "Reopen the atlas · "+document.title;
    const dialog = document.createElement("dialog");
    dialog.id = "editionChanged";
    dialog.setAttribute("aria-labelledby","editionChangedTitle");
    dialog.style.cssText="max-width:min(90%,480px);background:#fffdf5;border:1px solid #695321;border-radius:16px;"+
      "padding:25px;color:#143b36;font:16px/1.55 system-ui;box-shadow:0 0 0 100vmax #062b2bc7";
    const title=document.createElement("strong"), text=document.createElement("p"), entry=document.createElement("a");
    title.id="editionChangedTitle";
    title.style.fontSize="21px";
    title.textContent=changed ? "A different edition is selected" : "This tab cannot confirm its edition";
    text.textContent=(changed?"This tab holds a previous copy. ":"The local edition marker is missing or unreadable. ")+
      "Reopen the atlas before using its results. If the warning returns, check the installation receipt.";
    text.style.margin="12px 0 18px";
    entry.textContent="Reopen the atlas";
    entry.href="index.html?reopen="+token();
    entry.style.cssText="display:inline-block;background:#08493e;padding:12px 16px;border-radius:8px;color:white;font-weight:650";
    dialog.append(title,text,entry);
    dialog.addEventListener("cancel", e => e.preventDefault());
    document.body.append(dialog);
    dialog.showModal();
  }

  function confirmSelection() {
    if (retired || checking || document.hidden) return;
    checking=true;
    const tag=document.createElement("link");
    const timer=setTimeout(() => finish(null),15000);
    function finish(found) {
      if (!checking || !tag.isConnected) return;
      clearTimeout(timer);
      tag.remove();
      checking=false;
      if (found!=="v"+expected) stale(Boolean(found));
      else {
        host.dataset.selectionState="matched";
        const status=document.getElementById("edition") || document.getElementById("stamp");
        if (status) status.title="Selection "+expected.slice(0,12)+" · verify the release with the installation receipt";
      }
    }
    tag.rel="stylesheet";
    tag.onload=()=>finish(getComputedStyle(host).getPropertyValue("--fwaste-edition").trim());
    tag.onerror=()=>finish(null);
    tag.href="edition.css?check="+token();
    document.head.append(tag);
  }
  function pause() {
    clearInterval(interval);
    interval=undefined;
    window.removeEventListener("focus",confirmSelection);
    document.removeEventListener("visibilitychange",confirmSelection);
  }
  function resume() {
    if (retired) return;
    if (interval===undefined) {
      window.addEventListener("focus",confirmSelection);
      document.addEventListener("visibilitychange",confirmSelection);
      interval=setInterval(confirmSelection,60000);
    }
    confirmSelection();
  }
  window.addEventListener("pageshow",resume);
  window.addEventListener("pagehide",pause);
  resume();
})();
