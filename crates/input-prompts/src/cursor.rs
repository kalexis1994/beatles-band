//! The point sits at the apex of the spotlight arrow on a 64-unit grid.
pub const HOTSPOT: (u32, u32) = (4, 4);
pub const POINTER: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 64 64">
<defs>
  <linearGradient id="spotlight" x1="0" y1="0" x2="0.15" y2="1">
    <stop stop-color="#fffef0"/><stop offset=".27" stop-color="#fff4bd"/>
    <stop offset=".58" stop-color="#e7b250"/><stop offset=".86" stop-color="#ffe795"/>
    <stop offset="1" stop-color="#bf862d"/>
  </linearGradient>
  <linearGradient id="inset" x1="0" y1="0" x2="0" y2="1">
    <stop stop-color="#2b1b0f"/><stop offset=".68" stop-color="#975710"/>
    <stop offset="1" stop-color="#422510"/>
  </linearGradient>
  <path id="silhouette" d="M0 0L16 22H6L14 56H-14L-6 22H-16Z"/>
  <path id="echo" d="M0 0L4.6 4.6H2L4 12H-4L-2 4.6H-4.6Z"/>
</defs>
<g transform="translate(4 4) rotate(-36)" stroke-linejoin="round">
  <use href="#silhouette" fill="#34210e" stroke="#fff4c5" stroke-width="6"/>
  <use href="#silhouette" fill="url(#spotlight)" stroke="#30200f" stroke-width="3.6"/>
  <path d="M-11.5 54.4H11.5L10.8 51.8H-10.8Z" fill="#ae751f" opacity=".65"/>
  <path d="M-11 20L0 4.5L11 20" fill="none" stroke="#fffdea" stroke-width="1.6"/>
  <g fill="url(#inset)" stroke="#633807" stroke-width=".65">
    <use href="#echo" transform="translate(-2.7 34) scale(.82)"/>
    <use href="#echo" transform="translate(2.6 25) scale(.70)"/>
  </g>
</g></svg>"##;
