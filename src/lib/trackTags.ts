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
