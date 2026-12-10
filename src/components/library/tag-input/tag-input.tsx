import { Combobox } from "@base-ui/react/combobox";
import { useEffect, useRef, useState } from "react";
import { Input } from "@/components/ui/input";
import { tagColorStyle } from "@/lib/trackTags";
import { cn } from "@/lib/utils";
import { TagBadge } from "../tag-badge";

interface TagInputProps {
	tags: string[];
	suggestions?: readonly string[];
	onChange: (tags: string[]) => void;
	onBlur?: () => void;
	autoFocus?: boolean;
}

export function TagInput({
	tags,
	suggestions = [],
	onChange,
	onBlur,
	autoFocus,
}: TagInputProps) {
	const [inputValue, setInputValue] = useState("");
	const [selectedIndex, setSelectedIndex] = useState<number | null>(null);
	const inputRef = useRef<HTMLInputElement>(null);
	const [open, setOpen] = useState(false);
	const highlighted = useRef<string | undefined>(undefined);
	const query = inputValue.trim().toLocaleLowerCase();
	const matches = query
		? suggestions.filter(
				(tag) => !tags.includes(tag) && tag.toLocaleLowerCase().includes(query),
			)
		: [];

	const handleAddTag = (value: string) => {
		const trimmedValue = value.trim();
		const tag =
			suggestions.find(
				(suggestion) =>
					suggestion.toLocaleLowerCase() === trimmedValue.toLocaleLowerCase(),
			) ?? trimmedValue;
		if (tag && !tag.includes(",") && !tags.includes(tag)) {
			onChange([...tags, tag]);
		}
		setInputValue("");
		setSelectedIndex(null);
		setOpen(false);
	};

	const handleRemoveTag = (index: number) => {
		const newTags = [...tags];
		newTags.splice(index, 1);
		onChange(newTags);
		inputRef.current?.focus();

		// Adjust selection after removal
		if (selectedIndex !== null) {
			if (newTags.length === 0) {
				setSelectedIndex(null);
				inputRef.current?.focus();
			} else if (index <= selectedIndex) {
				setSelectedIndex(Math.max(0, selectedIndex - 1));
			}
		}
	};

	const handleKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
		if (e.nativeEvent.isComposing) return;
		// If we are typing in the input
		if (selectedIndex === null) {
			if (e.key === "Enter") {
				if (open && matches.length && highlighted.current) return;
				e.preventDefault();
				handleAddTag(inputValue);
			} else if (e.key === "Backspace" && !inputValue && tags.length > 0) {
				// Select the last tag when backspacing on empty input
				e.preventDefault();
				setSelectedIndex(tags.length - 1);
			} else if (
				e.key === "ArrowLeft" &&
				!inputValue &&
				tags.length > 0 &&
				inputRef.current?.selectionStart === 0
			) {
				// Move focus to tags if cursor is at the start
				e.preventDefault();
				setSelectedIndex(tags.length - 1);
			} else if (e.key === "Escape" && !(open && matches.length)) {
				inputRef.current?.blur();
			}
			return;
		}

		// If a tag is selected
		if (e.key === "ArrowLeft") {
			e.preventDefault();
			setSelectedIndex((prev) => (prev !== null && prev > 0 ? prev - 1 : prev));
		} else if (e.key === "ArrowRight") {
			e.preventDefault();
			if (selectedIndex === tags.length - 1) {
				setSelectedIndex(null);
				inputRef.current?.focus();
			} else {
				setSelectedIndex((prev) => (prev !== null ? prev + 1 : null));
			}
		} else if (e.key === "Backspace" || e.key === "Delete") {
			e.preventDefault();
			const indexToRemove = selectedIndex;
			handleRemoveTag(indexToRemove);
		} else if (e.key === "Escape") {
			e.preventDefault();
			setSelectedIndex(null);
			inputRef.current?.focus();
		} else if (e.key.length === 1 || e.key === "Enter") {
			// Start typing or press enter -> jump back to input
			setSelectedIndex(null);
			inputRef.current?.focus();
		}
	};

	useEffect(() => {
		if (autoFocus) {
			inputRef.current?.focus();
		}
	}, [autoFocus]);

	return (
		<fieldset
			aria-label="Track tags"
			className="flex min-h-10 w-full flex-wrap items-center gap-1.5 rounded-lg border border-input bg-background p-1.5 focus-within:outline-2 focus-within:outline-ring focus-within:outline-offset-2"
			onBlur={(event) => {
				if (!event.currentTarget.contains(event.relatedTarget)) onBlur?.();
			}}
		>
			{tags.map((tag, index) => (
				<span
					key={tag}
					className={cn(
						"outline-none rounded-full transition-all",
						selectedIndex === index
							? "ring-2 ring-primary ring-offset-1 ring-offset-background"
							: "",
					)}
				>
					<TagBadge tag={tag} onRemove={() => handleRemoveTag(index)} />
				</span>
			))}
			<Combobox.Root
				items={matches}
				filter={null}
				value={null}
				inputValue={inputValue}
				open={open && matches.length > 0}
				openOnInputClick={false}
				onOpenChange={setOpen}
				onItemHighlighted={(tag) => {
					highlighted.current = tag ?? undefined;
				}}
				onInputValueChange={(value, details) => {
					if (details.reason !== "input-change") return;
					setSelectedIndex(null);
					setInputValue(value);
					setOpen(Boolean(value.trim()));
				}}
				onValueChange={(tag) => {
					if (tag) handleAddTag(tag);
				}}
			>
				<Combobox.Input
					ref={inputRef}
					render={<Input />}
					aria-label="Add tag"
					onKeyDown={handleKeyDown}
					placeholder={tags.length === 0 ? "Add tags..." : ""}
					className="h-7 min-w-20 flex-1 border-0 bg-transparent px-1 text-xs focus-visible:outline-none"
				/>
				<Combobox.Portal>
					<Combobox.Positioner sideOffset={6} align="start" className="z-40">
						<Combobox.Popup className="w-[max(10rem,var(--anchor-width))] max-w-[calc(100vw-2rem)] overflow-hidden rounded-lg bg-surface-raised text-foreground shadow-[0_8px_24px_-6px_#000a]">
							<Combobox.List className="max-h-[min(13rem,var(--available-height))] overflow-auto p-1">
								{(tag: string) => (
									<Combobox.Item
										key={tag}
										value={tag}
										style={tagColorStyle(tag)}
										className="cursor-pointer rounded-md px-2.5 py-2 text-xs wrap-break-word text-(--tag-color) data-highlighted:bg-[color-mix(in_srgb,var(--tag-color)_10%,var(--surface-raised))]"
									>
										{tag}
									</Combobox.Item>
								)}
							</Combobox.List>
						</Combobox.Popup>
					</Combobox.Positioner>
				</Combobox.Portal>
			</Combobox.Root>
		</fieldset>
	);
}
