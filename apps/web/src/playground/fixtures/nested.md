# Nested Fences

A longer fence can wrap shorter blocks, so a reply can quote a whole document.

`````markdown
## Outer Document

The outer fence has five backticks; the inner one has four.

````markdown
### Inner Document

Inline `Document::push_str` stays code inside both fences.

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

~~~markdown
#### Quoted Reply

```typescript
const theme: string = "github-dark-default";
```
~~~

## Backticks Around Tildes

````markdown
#### Quoted Snippet

~~~typescript
export const stability = (fast: boolean) => (fast ? "fast" : "zero-flicker");
~~~
````
