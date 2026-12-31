import { $, api, chrome, el, photo, rupiah } from "/common.js";

let page = 1;
let request = 0;
let timer;

async function load(append = false) {
  page = append ? page + 1 : 1;
  const current = ++request;
  const params = new URLSearchParams({ q: $("#q").value, category: $("#category").value, page });
  try {
    const data = await api(`/products?${params}`);
    if (current !== request) return; // respons lama diabaikan
    const cards = data.items.map((p) =>
      el("a", { className: "card", href: `/product.html?p=${encodeURIComponent(p.slug)}` },
        photo(p),
        el("div", { className: "body" },
          el("div", { className: "muted" }, p.category_name || "Tanpa kategori"),
          el("h3", {}, p.name),
          el("div", { className: "price" }, rupiah(p.price)),
          el("div", { className: "muted" }, p.stock > 0 ? `Stok ${p.stock}` : "Stok habis"),
        )));
    if (append) $("#products").append(...cards);
    else $("#products").replaceChildren(...cards);
    $("#more").hidden = !data.has_more;
    $("#status").textContent = $("#products").children.length ? "" : "Belum ada produk yang cocok.";
  } catch (e) {
    if (current === request) $("#status").textContent = e.message;
  }
}

$("#q").addEventListener("input", () => {
  clearTimeout(timer);
  timer = setTimeout(load, 300);
});
$("#category").addEventListener("change", () => load());
$("#more").addEventListener("click", () => load(true));

async function start() {
  const s = await chrome();
  $("#hero-title").textContent = s.tagline || s.store_name;
  $("#hero-text").textContent = s.description;
  const categories = await api("/categories");
  $("#category").append(...categories.map((c) => el("option", { value: c.slug }, c.name)));
  await load();
}

start().catch((e) => ($("#status").textContent = e.message));
