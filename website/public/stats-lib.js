// Turns GitHub API answers into the shape the "Built in the open" section draws.
// Shared by functions/api/stats.js, scripts/stats.mjs and main.js.

export const REPO = "Dqrshan/viredesk";

// Checksum and licence files are not installs, so they are not counted.
const KINDS = [
  [".msi", "Windows installer"], [".exe", "Windows portable"], [".zip", "Windows ZIP"],
  [".AppImage", "AppImage"], [".deb", "Debian package"], [".rpm", "RPM package"],
  [".flatpak", "Flatpak"], [".tar.gz", "Linux tarball"],
];

export function publicStats(repo, releases) {
  const counts = new Map(KINDS.map(([, label]) => [label, 0]));
  for (const asset of releases.flatMap((r) => r.assets)) {
    const kind = KINDS.find(([ext]) => asset.name.endsWith(ext));
    if (kind) counts.set(kind[1], counts.get(kind[1]) + asset.download_count);
  }
  return {
    stars: repo.stargazers_count,
    forks: repo.forks_count,
    releases: releases.length,
    downloads: [...counts].map(([label, count]) => ({ label, count })),
  };
}

// GitHub keeps only 14 days of traffic, so earlier days are carried over.
export function mergeDays(previous, views, clones, created) {
  const days = new Map(previous.map((d) => [d.date, { ...d }]));
  for (const [key, unique, rows] of [["views", "viewers", views], ["clones", "cloners", clones]]) {
    for (const row of rows) {
      const date = row.timestamp.slice(0, 10);
      const day = days.get(date) ?? { date, views: 0, viewers: 0, clones: 0, cloners: 0 };
      day[key] = row.count;
      day[unique] = row.uniques;
      days.set(date, day);
    }
  }
  const from = created.slice(0, 10);
  return [...days.values()].filter((d) => d.date >= from).sort((a, b) => a.date.localeCompare(b.date));
}
