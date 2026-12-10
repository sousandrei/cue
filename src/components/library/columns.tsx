import type { ColumnDef } from "@tanstack/react-table";
import { AlertCircle, Play, Plus, Trash2 } from "lucide-react";
import { createContext, useContext, useState } from "react";

import { TagBadge } from "@/components/library/tag-badge";
import { TagInput } from "@/components/library/tag-input";
import { TrackImportIndicator } from "@/components/library/track-import-indicator";
import { Button } from "@/components/ui/button";
import type { dataTableFeatures } from "@/components/ui/data-table";
import type { Song } from "@/lib/tauri/core/types";
import { tagColorStyle, trackTags } from "@/lib/trackTags";

export type { Song };

export const CollectionTags = createContext<{
	suggestions: readonly string[];
	activeTag: string | null;
	onFilter: (tag: string) => void;
} | null>(null);

const TagsCell = ({
	song,
	onUpdate,
}: {
	song: Song;
	onUpdate: (id: string, tags: string) => void;
}) => {
	const [isEditing, setIsEditing] = useState(false);
	const collectionTags = useContext(CollectionTags);

	const tags = trackTags(song.tags);

	const handleTagsChange = (newTags: string[]) => {
		onUpdate(song.id, newTags.join(","));
	};

	if (isEditing) {
		return (
			<TagInput
				autoFocus
				tags={tags}
				suggestions={collectionTags?.suggestions}
				onChange={handleTagsChange}
				onBlur={() => setIsEditing(false)}
			/>
		);
	}

	return (
		<div className="flex min-h-9 flex-wrap items-center gap-1.5">
			{tags.map((tag) =>
				collectionTags ? (
					<Button
						key={tag}
						variant="ghost"
						type="button"
						style={tagColorStyle(tag)}
						className="h-7 max-w-full rounded-full bg-surface-raised px-2 text-xs text-(--tag-color) hover:bg-[color-mix(in_srgb,var(--tag-color)_10%,var(--surface-raised))] hover:text-(--tag-color) aria-pressed:border-(--tag-color)"
						aria-label={`Filter by ${tag}`}
						aria-pressed={collectionTags.activeTag === tag}
						title={`Filter by ${tag}`}
						onClick={() => collectionTags.onFilter(tag)}
					>
						<span className="truncate">{tag}</span>
					</Button>
				) : (
					<TagBadge key={tag} tag={tag} />
				),
			)}
			<Button
				variant="ghost"
				type="button"
				size={tags.length ? "icon" : "sm"}
				className={
					tags.length
						? "size-7 text-muted-foreground"
						: "px-2 text-xs text-muted-foreground"
				}
				onClick={() => setIsEditing(true)}
				aria-label={`Edit tags for ${song.title}`}
				title="Edit tags"
			>
				<Plus className="size-3" aria-hidden="true" />
				{tags.length === 0 && "Add tags"}
			</Button>
		</div>
	);
};

export const createColumns = (
	handleDelete: (id: string) => void,
	handleUpdateTags: (id: string, tags: string) => void,
	missingIds: Set<string>,
	rekordboxSupported = true,
	playback?: {
		songId?: string;
		onLoad: (song: Song) => void;
	},
): ColumnDef<typeof dataTableFeatures, Song>[] => {
	const columns: ColumnDef<typeof dataTableFeatures, Song>[] = [
		{
			accessorKey: "title",
			header: "Name",
			size: 220,
			minSize: 200,
			cell: ({ row }) => {
				const isMissing = missingIds.has(row.original.id);
				return (
					<div
						className={`flex items-center gap-2 font-medium ${
							isMissing ? "text-destructive" : "text-foreground"
						}`}
						title={
							isMissing ? "File missing locally. Use Sync to re-download." : ""
						}
					>
						{playback && (
							<Button
								variant={
									playback.songId === row.original.id ? "outline" : "ghost"
								}
								size="icon"
								className="size-8"
								disabled={isMissing}
								data-load-track=""
								aria-label={`Load ${row.original.title} into player`}
								aria-pressed={playback.songId === row.original.id}
								title={
									playback.songId === row.original.id
										? "Loaded in player"
										: "Load into player"
								}
								onClick={(event) => {
									if (playback.songId !== row.original.id)
										playback.onLoad(row.original);
									if (event.detail > 0) event.currentTarget.blur();
								}}
							>
								<Play aria-hidden="true" />
							</Button>
						)}
						{isMissing && <AlertCircle className="w-4 h-4 text-destructive" />}
						<span className="truncate">{row.getValue("title")}</span>
						{rekordboxSupported && (
							<TrackImportIndicator
								status={row.original.rekordbox?.status}
								title={row.original.title}
							/>
						)}
					</div>
				);
			},
		},
		{
			accessorKey: "artist",
			header: "Artist",
			size: 140,
			minSize: 120,
			cell: ({ row }) => (
				<div className="text-muted-foreground truncate">
					{row.getValue("artist")}
				</div>
			),
		},
		{
			id: "bpm",
			header: "BPM",
			size: 80,
			accessorFn: (song) => song.rekordbox?.bpm ?? undefined,
			sortFn: (left, right) =>
				(left.original.rekordbox?.bpm ?? 0) -
				(right.original.rekordbox?.bpm ?? 0),
			sortUndefined: "last",
			cell: ({ row }) => (
				<span className="tabular-nums text-muted-foreground">
					{row.original.rekordbox?.bpm?.toLocaleString(undefined, {
						maximumFractionDigits: 2,
					}) ?? "—"}
				</span>
			),
		},
		{
			id: "key",
			header: "Key",
			size: 64,
			accessorFn: (song) => song.rekordbox?.key ?? undefined,
			cell: ({ row }) => (
				<span className="text-muted-foreground">
					{row.original.rekordbox?.key ?? "—"}
				</span>
			),
		},
		{
			accessorKey: "album",
			header: "Album",
			size: 140,
			minSize: 120,
			cell: ({ row }) => (
				<div className="text-muted-foreground italic truncate">
					{row.getValue("album") || "Unknown"}
				</div>
			),
		},
		{
			accessorKey: "tags",
			header: "Tags",
			size: 220,
			minSize: 200,
			cell: ({ row }) => (
				<TagsCell song={row.original} onUpdate={handleUpdateTags} />
			),
		},
		{
			id: "actions",
			enableSorting: false,
			header: () => <div className="text-right">Actions</div>,
			size: 64,
			cell: ({ row }) => (
				<div className="text-right">
					<Button
						variant="ghost"
						size="icon"
						aria-label={`Remove ${row.original.title}`}
						onClick={() => handleDelete(row.original.id)}
						className="text-muted-foreground hover:text-destructive hover:bg-destructive/10 transition-colors"
					>
						<Trash2 className="w-4 h-4" />
					</Button>
				</div>
			),
		},
	];
	return rekordboxSupported
		? columns
		: columns.filter((column) => column.id !== "bpm" && column.id !== "key");
};
