import type { Meta, StoryObj } from "@storybook/react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { expect, fn, userEvent, within } from "@/test/story";
import { TagInput } from "./tag-input";

function Example({
	onBlur,
	initialTags = ["house"],
	suggestions,
	autoFocus,
}: {
	onBlur: () => void;
	initialTags?: string[];
	suggestions?: string[];
	autoFocus?: boolean;
}) {
	const [tags, setTags] = useState(initialTags);
	return (
		<div className="w-80 max-w-[calc(100vw-2rem)] space-y-4">
			<TagInput
				tags={tags}
				suggestions={suggestions}
				autoFocus={autoFocus}
				onChange={setTags}
				onBlur={onBlur}
			/>
			<Button variant="outline">Done editing</Button>
			<p className="text-xs text-muted-foreground" role="status">
				{tags.length} tags
			</p>
		</div>
	);
}
const meta = {
	title: "Patterns/Tag input",
	component: Example,
	args: { onBlur: fn() },
} satisfies Meta<typeof Example>;
export default meta;
type Story = StoryObj<typeof meta>;
export const KeyboardEditing: Story = {
	play: async ({ canvasElement, args }) => {
		const canvas = within(canvasElement);
		const input = canvas.getByRole("combobox", { name: "Add tag" });
		await userEvent.type(input, "techno{Enter}");
		await expect(canvas.getByText("2 tags")).toBeVisible();
		await userEvent.type(input, "techno{Enter}");
		await expect(canvas.getByText("2 tags")).toBeVisible();
		await userEvent.keyboard("{Backspace}{Backspace}");
		await expect(canvas.getByText("1 tags")).toBeVisible();
		await userEvent.click(
			canvas.getByRole("button", { name: "Remove house tag" }),
		);
		await expect(canvas.getByText("0 tags")).toBeVisible();
		await expect(input).toHaveFocus();
		await userEvent.click(canvas.getByRole("button", { name: "Done editing" }));
		await expect(args.onBlur).toHaveBeenCalledOnce();
	},
};
export const Suggestions: Story = {
	args: { suggestions: ["Drum and Bass", "Drop and Bop", "house"] },
	play: async ({ canvasElement, args }) => {
		const canvas = within(canvasElement);
		const page = within(canvasElement.ownerDocument.body);
		const input = canvas.getByRole("combobox", { name: "Add tag" });
		await userEvent.type(input, "D");
		await expect(
			await page.findByRole("option", { name: "Drum and Bass" }),
		).toBeVisible();
		await userEvent.click(page.getByRole("option", { name: "Drop and Bop" }));
		await expect(canvas.getByText("Drop and Bop")).toBeVisible();
		await expect(args.onBlur).not.toHaveBeenCalled();
		await userEvent.type(input, "D{ArrowDown}{Enter}");
		await expect(canvas.getByText("Drum and Bass")).toBeVisible();
		await userEvent.type(input, "disco{Enter}");
		await expect(canvas.getByText("disco")).toBeVisible();
	},
};
export const SuggestionsOnOpen: Story = {
	args: {
		autoFocus: true,
		suggestions: ["Drum and Bass", "Drop and Bop", "house"],
	},
	play: async ({ canvasElement, args }) => {
		const canvas = within(canvasElement);
		const page = within(canvasElement.ownerDocument.body);
		const input = canvas.getByRole("combobox", { name: "Add tag" });
		await expect(input).toHaveFocus();
		await expect(page.queryByRole("option", { name: "house" })).toBeNull();
		await userEvent.click(
			await page.findByRole("option", { name: "Drop and Bop" }),
		);
		await expect(canvas.getByText("Drop and Bop")).toBeVisible();
		await expect(args.onBlur).not.toHaveBeenCalled();
		await userEvent.click(input);
		await expect(
			await page.findByRole("option", { name: "Drum and Bass" }),
		).toBeVisible();
		await expect(
			page.queryByRole("option", { name: "Drop and Bop" }),
		).toBeNull();
		await userEvent.keyboard("{Escape}");
		await expect(input).toHaveAttribute("aria-expanded", "false");
	},
};
export const LongTags: Story = {
	args: {
		initialTags: [
			"Progressive house",
			"A very long tag that should stay inside the field",
		],
	},
};
