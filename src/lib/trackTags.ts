export function trackTags(value?: string | null) {
	return [
		...new Set(
			(value ?? "")
				.split(",")
				.map((tag) => tag.trim())
				.filter(Boolean),
		),
	];
}

import type { CSSProperties } from "react";

// Keep this order stable so existing tags keep their color.
const tagPalette = [
	"#b58aff",
	"#ff9abc",
	"#84d7c3",
	"#ffc37d",
	"#90b7ff",
	"#e4a0f1",
	"#b7cf82",
	"#ff9e8e",
	"#7dcce7",
	"#d5a5ff",
	"#f0ce7d",
	"#8cdb9f",
	"#f4a1d9",
	"#95a6ff",
	"#8edbd9",
	"#e9b5a0",
] as const;

export function tagColorStyle(
	tag: string,
): CSSProperties & { "--tag-color": string } {
	const label = tag.trim().normalize("NFC").toLowerCase();
	let hash = 0x811c9dc5;
	for (let index = 0; index < label.length; index++) {
		hash = Math.imul(hash ^ label.charCodeAt(index), 0x01000193);
	}
	// Mix the bits so small spelling changes do not systematically use nearby colors.
	hash = Math.imul(hash ^ (hash >>> 16), 0x85ebca6b);
	hash = Math.imul(hash ^ (hash >>> 13), 0xc2b2ae35);
	const color = ((hash ^ (hash >>> 16)) >>> 0) % tagPalette.length;
	return { "--tag-color": tagPalette[color] };
}
