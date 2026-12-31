// Seluruh teks dari server dimasukkan sebagai text node (bukan HTML).
export function el(tag, props = {}, ...children) {
  const node = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (k in node) node[k] = v;
    else node.setAttribute(k, v);
  }
  node.append(...children.filter((c) => c !== null && c !== undefined && c !== false));
  return node;
}

export const $ = (selector) => document.querySelector(selector);

export async function api(path, { method = "GET", body } = {}) {
  const headers = { "X-Requested-With": "fetch" };
  if (body && !(body instanceof FormData)) {
    headers["Content-Type"] = "application/json";
    body = JSON.stringify(body);
  }
  const res = await fetch(`/api${path}`, { method, headers, body });
  const data = await res.json().catch(() => ({}));
  if (!res.ok) {
    const error = new Error(data.error || `Gagal memuat (${res.status})`);
    error.status = res.status;
    throw error;
  }
  return data;
}

export const rupiah = (n) =>
  new Intl.NumberFormat("id-ID", { style: "currency", currency: "IDR", maximumFractionDigits: 0 }).format(n);

export function photo(product) {
  return product.image_url
    ? el("img", { className: "photo", src: product.image_url, alt: product.name, loading: "lazy" })
    : el("div", { className: "photo" }, "Belum ada foto");
}

export function whatsappUrl(settings, product) {
  if (!settings.whatsapp_number) return "";
  const text = product
    ? settings.whatsapp_message
        .replaceAll("{produk}", product.name)
        .replaceAll("{harga}", rupiah(product.price))
    : `Halo ${settings.store_name}`;
  return `https://wa.me/${settings.whatsapp_number}?text=${encodeURIComponent(text)}`;
}

export function external(label, href, className = "btn ghost") {
  return href ? el("a", { href, className, target: "_blank", rel: "noopener noreferrer" }, label) : null;
}

export async function chrome() {
  const s = await api("/settings");
  document.title = `${s.store_name} — ${s.tagline}`;
  $(".brand").replaceChildren(s.store_name, el("small", {}, s.tagline));
  const notice = $(".notice");
  notice.textContent = s.announcement;
  notice.hidden = !s.announcement;
  $("#links").replaceChildren(
    ...[external("WhatsApp", whatsappUrl(s)), external("Facebook Marketplace", s.facebook_url)].filter(Boolean),
  );
  $("footer .wrap").replaceChildren(
    el("strong", {}, s.store_name),
    ...[s.address, s.opening_hours, s.email].filter(Boolean).map((t) => el("div", {}, t)),
  );
  return s;
}
