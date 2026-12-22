/** Shows an icon, a symbol or an image over people who are muted or deafened. */
export default {
  stylesheet: 'badge.css',

  mount(element) {
    const badge = document.createElement('div');
    badge.className = 'badge';
    badge.append(document.createElement('img'), document.createElement('span'));
    element.append(badge);
  },

  update(element, { badge }) {
    const target = element.querySelector(':scope > .badge');
    target.classList.toggle('visible', badge !== null);
    // The content stays while it fades out.
    if (!badge) return;
    target.dataset.corner = badge.corner;
    target.style.setProperty('--badge-size', badge.size / 100);
    const [image, text] = target.children;
    image.hidden = !badge.url;
    if (badge.url && image.getAttribute('src') !== badge.url) image.src = badge.url;
    text.textContent = badge.text ?? '';
  },
};
