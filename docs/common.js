// Set the palette before the first paint, even if storage is unavailable.
let savedTheme;
try { savedTheme = localStorage.getItem('canopy-theme'); } catch {}
const systemTheme = matchMedia('(prefers-color-scheme: dark)');
function applyTheme(theme) {
  document.documentElement.dataset.theme = theme;
  document.querySelector('meta[name="theme-color"]').content = theme === 'dark' ? '#080f2b' : '#e3f3f9';
}
applyTheme(['light','dark'].includes(savedTheme) ? savedTheme : systemTheme.matches ? 'dark' : 'light');

const $ = selector => document.querySelector(selector);
const all = selector => [...document.querySelectorAll(selector)];
function select(group, index) {
  all(group+' button').forEach((b,i)=>b.setAttribute('aria-pressed',String(i===index)));
}
function choices(group, fn) {
  all(group+' button').forEach((button,i)=>button.onclick=()=>{
    select(group,i);
    fn(i);
  });
}

document.addEventListener('DOMContentLoaded', () => {
  const theme = $('#theme');
  function showTheme(value) {
    applyTheme(value);
    theme.setAttribute('aria-pressed', String(value === 'dark'));
    theme.title = value === 'dark' ? 'Switch to light mode' : 'Switch to dark mode';
    document.dispatchEvent(new Event('themechange'));
  }
  theme.hidden = false;
  theme.onclick = () => {
    savedTheme = document.documentElement.dataset.theme === 'dark' ? 'light' : 'dark';
    try { localStorage.setItem('canopy-theme', savedTheme); } catch {}
    showTheme(savedTheme);
  };
  systemTheme.addEventListener('change', event => {
    if (!savedTheme) showTheme(event.matches ? 'dark' : 'light');
  });
  showTheme(document.documentElement.dataset.theme);
});
