import { createFileRoute } from "@tanstack/react-router";
import { Music, RefreshCw, Search, X } from "lucide-react";
import { useMemo, useRef, useState } from "react";

import { EmptyState } from "@/components/empty-state";
import { Header } from "@/components/header";
import { CollectionTags, createColumns } from "@/components/library/columns";
import { Player } from "@/components/library/player";
import { RekordboxConnection } from "@/components/library/rekordbox-connection";
import { Button } from "@/components/ui/button";
import { DataTable } from "@/components/ui/data-table";
import { Input } from "@/components/ui/input";
import { Page } from "@/components/ui/page";
import {
	useAudioPlayer,
	useAudioPlayerSelection,
} from "@/hooks/useAudioPlayer";
import { useLibrarySongs } from "@/hooks/useLibrarySongs";
import { tagColorStyle, trackTags } from "@/lib/trackTags";

export const Route = createFileRoute("/library")({
	component: Library,
});

function ConnectedPlayer() {
	const player = useAudioPlayer();
	return (
		<Player
			{...player}
			onToggle={player.toggle}
			onSeek={player.seek}
			onSkipBar={player.skipBar}
			onVolumeChange={player.setVolume}
			onClose={player.stop}
		/>
	);
}

function Library() {
	const player = useAudioPlayerSelection();
	const [query, setQuery] = useState("");
	const [activeTag, setActiveTag] = useState<string | null>(null);
	const collectionSearch = useRef<HTMLInputElement>(null);
	const {
		songs,
		loading,
		missingIds,
		rekordbox,
		refreshingRekordbox,
		refreshRekordbox,
		handleDelete,
		handleUpdateTags,
		handleSyncAll,
	} = useLibrarySongs();

	const rekordboxSupported = rekordbox?.supported === true;
	const columns = useMemo(
		() =>
			createColumns(
				handleDelete,
				handleUpdateTags,
				missingIds,
				rekordboxSupported,
				{
					songId: player.songId,
					onPlay: player.playSong,
				},
			),
		[
			handleDelete,
			handleUpdateTags,
			missingIds,
			rekordboxSupported,
			player.songId,
			player.playSong,
		],
	);
	const normalizedQuery = query.trim().toLocaleLowerCase();
	const suggestions = useMemo(
		() =>
			[...new Set(songs.flatMap((song) => trackTags(song.tags)))].sort((a, b) =>
				a.localeCompare(b),
			),
		[songs],
	);
	const filteredSongs = songs.filter(
		(song) =>
			(!activeTag || trackTags(song.tags).includes(activeTag)) &&
			[song.title, song.artist, song.album, song.tags].some((value) =>
				value?.toLocaleLowerCase().includes(normalizedQuery),
			),
	);

	return (
		<Page maxWidth="lg" scrollMode="contained">
			<Header
				title="Collection"
				subtitle="Your tracks, ready for the next set."
				actionClassName="w-full md:w-auto"
				action={
					<div className="flex w-full flex-wrap items-center justify-between gap-3 md:justify-end">
						<div className="relative w-full sm:w-72">
							<Search
								className="pointer-events-none absolute left-3 top-3 size-4 text-muted-foreground"
								aria-hidden="true"
							/>
							<Input
								ref={collectionSearch}
								type="search"
								aria-label="Search collection"
								placeholder="Search tracks, artists, or tags"
								value={query}
								onChange={(event) => setQuery(event.target.value)}
								className="pl-9"
							/>
						</div>
						<div className="flex w-full flex-wrap items-center justify-between gap-3 sm:w-auto sm:justify-end">
							{missingIds.size > 0 && (
								<Button
									variant="outline"
									size="sm"
									onClick={handleSyncAll}
									className="flex items-center gap-2"
								>
									<RefreshCw className="w-4 h-4" />
									Sync
									<span className="ml-1 rounded-full bg-destructive text-destructive-foreground text-xs font-semibold px-1.5 py-0.5">
										{missingIds.size}
									</span>
								</Button>
							)}
							<RekordboxConnection
								status={rekordbox}
								refreshing={refreshingRekordbox}
								onRefresh={refreshRekordbox}
							/>
						</div>
					</div>
				}
			/>
			<section
				aria-label="Music collection"
				className="flex min-h-0 min-w-0 flex-1 flex-col gap-4"
			>
				<ConnectedPlayer />
				{activeTag && (
					<div className="flex items-center gap-2 text-xs text-muted-foreground">
						<span>Filtered by</span>
						<Button
							variant="outline"
							type="button"
							size="sm"
							style={tagColorStyle(activeTag)}
							className="h-7 max-w-[75%] rounded-full border-(--tag-color) bg-surface-raised px-2.5 text-(--tag-color) hover:border-(--tag-color) hover:bg-[color-mix(in_srgb,var(--tag-color)_10%,var(--surface-raised))]"
							aria-label={`Clear ${activeTag} tag filter`}
							onClick={() => {
								setActiveTag(null);
								collectionSearch.current?.focus();
							}}
						>
							<span className="truncate">{activeTag}</span>
							<X className="size-3.5" aria-hidden="true" />
						</Button>
					</div>
				)}
				{!loading && !songs.length ? (
					<EmptyState
						icon={Music}
						title="Your library is empty"
						description="Synced songs will appear here."
					/>
				) : (
					<CollectionTags.Provider
						value={{ suggestions, activeTag, onFilter: setActiveTag }}
					>
						<DataTable
							fill
							caption="Music collection"
							columns={columns}
							data={filteredSongs}
							getRowId={(song) => song.id}
							activeRowId={player.songId}
							loading={loading}
							emptyMessage={
								activeTag && !normalizedQuery
									? "No tracks have this tag."
									: "No tracks match your search."
							}
						/>
					</CollectionTags.Provider>
				)}
			</section>
		</Page>
	);
}
