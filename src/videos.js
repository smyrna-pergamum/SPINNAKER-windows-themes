// Video wallpapers: free Pexels clips (Pexels License: free to use, no
// attribution required; we credit them anyway). Files are downloaded once
// in 1080p into the app's data folder and played on a loop behind the
// desktop icons. Each clip lists the weather it suits.
import { api, isTauri } from './api.js';

const px = (id, fps) => `https://videos.pexels.com/video-files/${id}/${id}-hd_1920_1080_${fps}fps.mp4`;
const page = (id) => `https://www.pexels.com/video/${id}/`;
// Pexels has a still frame for some clips; the others show a plain tile.
const HAS_STILL = new Set([1484703, 6527468, 6527469, 5700949, 852435, 4991088, 5865887, 5609205, 6057656]);
const still = (id) => (HAS_STILL.has(id) ? `https://images.pexels.com/videos/${id}/pictures/preview-0.jpg` : null);
const V = (key, id, fps, title, author, weather) => ({ key, id, url: px(id, fps), page: page(id), thumb: still(id), title, author, weather });

export const VIDEOS = [
  V('rain-night', 1484703, 25, 'A Rainy Night', 'Jake Heinemann', ['rain', 'drizzle']),
  V('rain-street', 12570193, 24, 'Street During Rain at Night', 'Ricky Esquivel', ['rain']),
  V('snow-night', 6527468, 25, 'Snow Falling at Night', 'gusat silviu', ['snow']),
  V('snow-street', 6527469, 25, 'A Snow Falling at Night', 'gusat silviu', ['snow']),
  V('aurora-1', 5700949, 25, 'Northern Lights Time Lapse', 'Pexels', []),
  V('aurora-2', 852435, 30, 'Time Lapse Video of Aurora Borealis', 'Pexels', []),
  V('ocean', 9209847, 24, 'Aerial Footage of Calm Water on a Sea', 'Pexels', []),
  V('earth', 10925862, 30, 'View on Earth from Space', 'Crime Lab', []),
  V('milkyway', 13382270, 24, 'Time Lapse of Milky Way in Night Sky', 'Dmitry Varennikov', ['clear-night']),
  V('stars-mountain', 4991088, 30, 'Time Lapse Footage of a Starry Night', 'Dmitry Varennikov', ['clear-night']),
  V('sky-blue', 11868811, 30, 'Clouds in Blue Sky', 'Pexels', ['clear']),
  V('clouds', 5865887, 30, 'Moving Clouds Time Lapse', 'Pexels', ['cloudy']),
  V('clouds-forming', 5609205, 30, 'Clouds Formation Beneath the Blue Sky', 'Pexels', ['cloudy', 'clear']),
  V('storm', 11025478, 24, 'Thunderstorm at Night with Lightning Strikes', 'Guidance Pillar Production', ['storm']),
  V('storm-2', 9711025, 24, 'Lightning Strikes at Night', 'Jose Gabriel Ortega Castro', ['storm']),
  V('fog', 6057656, 24, 'A Footage of a Foggy Morning', 'Pexels', ['fog']),
];

export const videoByKey = (k) => VIDEOS.find((v) => v.key === k);

/** Clips offered for each live theme, best first. */
export const THEME_VIDEOS = {
  'live-rain': ['rain-night', 'rain-street'],
  'live-snow': ['snow-night', 'snow-street'],
  'live-aurora': ['aurora-1', 'aurora-2'],
  'live-ocean': ['ocean'],
  'live-space': ['earth', 'milkyway', 'stars-mountain'],
  'live-warp': ['milkyway'],
};

/** The clip that matches the weather right now (kind from weather.js). */
export function videoForWeather(wx) {
  if (!wx) return videoByKey('clouds');
  const kind = wx.kind === 'clear' && !wx.isDay ? 'clear-night' : wx.kind;
  const list = VIDEOS.filter((v) => v.weather.includes(kind));
  if (!list.length) return videoByKey(wx.isDay ? 'clouds' : 'milkyway');
  // Same clip all day, a different one on the next day.
  return list[Math.floor(Date.now() / 864e5) % list.length];
}

/** Local file URL for a clip, downloading it the first time. */
export async function videoSrc(v) {
  if (!isTauri) return v.url;
  const path = await api.downloadVideo(v.url, v.id);
  const { convertFileSrc } = await import('@tauri-apps/api/core');
  return convertFileSrc(path);
}
