/**
 * Whether any of a review's links is a pull request: approving such a review is the user's word to
 * merge it. Rust's `links_pull_request` words the phone's button by the same rule;
 * `conformance/review-links.json` holds the two together.
 */
export function linksPullRequest(urls: readonly string[]): boolean {
  return urls.some((url) => /\/pull\/\d+/.test(url));
}
