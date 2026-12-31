import { $, api, chrome, el, external, photo, rupiah, whatsappUrl } from "/common.js";

async function start() {
  const slug = new URLSearchParams(location.search).get("p") || "";
  const s = await chrome();
  const p = await api(`/products/${encodeURIComponent(slug)}`);
  document.title = `${p.name} — ${s.store_name}`;
  $("#detail").replaceChildren(
    photo(p),
    el("div", {},
      el("div", { className: "muted" }, p.category_name || "Tanpa kategori"),
      el("h1", {}, p.name),
      el("div", { className: "price" }, rupiah(p.price)),
      el("p", {}, p.stock > 0 ? `Stok tersedia: ${p.stock}` : "Stok habis"),
      el("div", { className: "row" },
        external("Pesan lewat Toco", p.toco_url, "btn"),
        external("Tanya via WhatsApp", whatsappUrl(s, p)),
        external("Facebook Marketplace", s.facebook_url),
      ),
      el("p", { className: "pre" }, p.description),
    ),
  );
  $("#status").textContent = "";
}

start().catch((e) => ($("#status").textContent = e.status === 404 ? "Produk tidak ditemukan." : e.message));
