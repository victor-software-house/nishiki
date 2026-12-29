# Nested Fences

A longer fence can hold shorter ones, so a reply can
quote a whole document.

`````markdown
## Outer Document

The outer fence has five backticks, the inner four.

````markdown
### Inner Document

`Document::push_str` stays code inside both fences.

```rust
fn lex(doc: &mut Document) -> usize {
    doc.lex(Until::End).len()
}
```

```sql
SELECT language, count(*) AS fences
FROM samples
GROUP BY language;
```
````
`````

## Tildes Around Backticks

````markdown
#### Quoted Reply

```typescript
const theme: string = "github-dark-default";
```
````

## Backticks Around Tildes

````markdown
#### Quoted Snippet

```typescript
const mode = fast ? "fast" : "zero-flicker";
```
````
