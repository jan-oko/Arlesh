import { describe, expect, it } from "vitest";
import corpus from "@conformance/review-links.json";
import { linksPullRequest } from "./review-links";

describe("linksPullRequest", () => {
  it.each(corpus.cases)("reads $url as $pullRequest", ({ url, pullRequest }) => {
    expect(linksPullRequest([url])).toBe(pullRequest);
  });
});
