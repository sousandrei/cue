import { Slider } from "@base-ui/react/slider";
import { Loader2, Music2, Pause, Play, Volume2, X } from "lucide-react";
import { Waveform } from "@/components/library/waveform";
import { Button } from "@/components/ui/button";
import type { AudioPlayerState } from "@/hooks/useAudioPlayer";
import { formatTime } from "@/lib/audio";
import type { TrackAnalysis } from "@/lib/tauri/core/types";

interface PlayerProps extends AudioPlayerState {
	analysis?: TrackAnalysis | null;
	analysisStatus?: "idle" | "loading" | "ready" | "unavailable" | "error";
	onToggle: () => void;
	onSeek: (position: number) => void;
	onVolumeChange: (volume: number) => void;
	onClose: () => void;
	onSkipBar?: (direction: -1 | 1) => void;
	getPosition?: (frameTime?: number) => number;
}

function PlayerSlider({
	label,
	value,
	max,
	step,
	disabled,
	valueText,
	onChange,
	onSkipBar,
}: {
	label: string;
	value: number;
	max: number;
	step: number;
	disabled?: boolean;
	valueText: string;
	onChange: (value: number) => void;
	onSkipBar?: (direction: -1 | 1) => void;
}) {
	return (
		<Slider.Root
			data-audio-seek={onSkipBar ? "" : undefined}
			value={value}
			min={0}
			max={max}
			step={step}
			disabled={disabled}
			onValueChange={onChange}
			onKeyDownCapture={(event) => {
				if (
					onSkipBar &&
					!event.altKey &&
					!event.ctrlKey &&
					!event.metaKey &&
					!event.shiftKey &&
					(event.key === "ArrowLeft" || event.key === "ArrowRight")
				) {
					event.preventDefault();
					event.stopPropagation();
					onSkipBar(event.key === "ArrowLeft" ? -1 : 1);
				}
			}}
			className="min-w-0 flex-1 data-disabled:opacity-40"
		>
			<Slider.Control className="flex h-7 w-full touch-none items-center select-none cursor-pointer">
				<Slider.Track className="relative h-1.5 w-full rounded-full bg-muted">
					<Slider.Indicator className="rounded-full bg-primary" />
					<Slider.Thumb
						aria-label={label}
						aria-valuetext={valueText}
						className="size-3 rounded-full bg-primary shadow-sm outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-3 focus-visible:ring-offset-card"
					/>
				</Slider.Track>
			</Slider.Control>
		</Slider.Root>
	);
}

export function Player({
	song,
	playing,
	loading,
	position,
	duration,
	volume,
	error,
	onToggle,
	onSeek,
	onVolumeChange,
	onClose,
	analysis,
	analysisStatus,
	onSkipBar,
	getPosition,
}: PlayerProps) {
	const hasWaveform =
		analysis && (analysis.waveform.length > 0 || analysis.beats.length > 0);
	return (
		<section
			aria-label="Track player"
			data-audio-player=""
			className="shrink-0 rounded-xl border border-border bg-card px-4 py-3"
		>
			<div className="flex min-w-0 items-center gap-3">
				<Button
					size="icon"
					variant={song ? "default" : "outline"}
					disabled={!song || loading}
					onClick={onToggle}
					aria-label={
						playing ? "Pause track" : error ? "Retry playback" : "Play track"
					}
				>
					{loading ? (
						<Loader2 className="animate-spin" aria-hidden="true" />
					) : playing ? (
						<Pause aria-hidden="true" />
					) : (
						<Play aria-hidden="true" />
					)}
				</Button>

				<div className="min-w-0 flex-1">
					<p className="truncate text-sm font-medium">
						{song?.title ?? "Listen to your collection"}
					</p>
					<p className="truncate text-xs text-muted-foreground">
						{song?.artist ?? "Press play on a track in the table."}
					</p>
				</div>
				<div className="flex w-20 items-center gap-2 sm:w-28">
					<Volume2
						className="size-4 shrink-0 text-muted-foreground"
						aria-hidden="true"
					/>
					<PlayerSlider
						label="Volume"
						value={volume}
						max={1}
						step={0.01}
						valueText={`${Math.round(volume * 100)}%`}
						onChange={onVolumeChange}
					/>
				</div>
				{song ? (
					<Button
						variant="ghost"
						size="icon"
						aria-label="Close player and stop playback"
						onClick={onClose}
					>
						<X aria-hidden="true" />
					</Button>
				) : (
					<Music2 className="size-4 text-muted-foreground" aria-hidden="true" />
				)}
			</div>
			<div className="relative flow-root h-40">
				{hasWaveform ? (
					<Waveform
						key={song?.id}
						analysis={analysis}
						position={position}
						duration={duration}
						onSeek={onSeek}
						playing={playing}
						getPosition={getPosition}
					/>
				) : (
					<div className="absolute inset-x-0 bottom-0 top-3 grid place-items-center rounded-md bg-background/50 px-3 text-center">
						{song && (
							<p role="status" className="text-xs text-muted-foreground">
								{analysisStatus === "loading"
									? "Loading waveform…"
									: analysisStatus === "error"
										? "Could not load waveform."
										: "No waveform available for this track."}
							</p>
						)}
					</div>
				)}
			</div>
			<div className="mt-2 flex h-7 items-center gap-3">
				<span className="w-10 text-xs tabular-nums text-muted-foreground">
					{formatTime(position)}
				</span>
				{!hasWaveform ? (
					<PlayerSlider
						label="Playback position"
						value={Math.min(position, duration || 0)}
						max={duration || 1}
						step={0.1}
						disabled={!song || !duration}
						valueText={`${formatTime(position)} of ${formatTime(duration)}`}
						onChange={onSeek}
						onSkipBar={onSkipBar}
					/>
				) : (
					<div className="flex-1" />
				)}
				<span className="w-10 text-right text-xs tabular-nums text-muted-foreground">
					{formatTime(duration)}
				</span>
			</div>
			{error && (
				<p role="alert" className="mt-1 text-xs text-destructive">
					{error}
				</p>
			)}
			{loading && (
				<p role="status" className="sr-only">
					Loading audio…
				</p>
			)}
		</section>
	);
}
