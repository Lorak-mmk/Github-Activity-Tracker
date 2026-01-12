pub const REVIEWS_QUERY: &str = r#"
query($user: String!, $after: String) {
  search(type: ISSUE, query: $user, first: 50, after: $after) {
    pageInfo { hasNextPage endCursor }
    nodes {
      ... on PullRequest {
        id
        number
        title
        url
        repository { nameWithOwner }
        reviews(first: 20, states: [APPROVED, CHANGES_REQUESTED, COMMENTED]) {
          nodes {
            id
            body
            submittedAt
            state
            url
            author { login }
          }
        }
      }
    }
  }
}
"#;

pub const COMMIT_CONTRIBUTIONS_QUERY: &str = r#"
query($login: String!, $from: DateTime!, $to: DateTime!) {
  user(login: $login) {
    contributionsCollection(from: $from, to: $to) {
      commitContributionsByRepository {
        repository { nameWithOwner }
        contributions(first: 100) {
          nodes {
            commit {
              oid
              url
              messageHeadline
              committedDate
            }
          }
        }
      }
    }
  }
}
"#;
