## ADDED Requirements

### Requirement: A lone at sign is spoken

A `@` that survived every earlier phase (a mention `@tianyicui`, a bare `@` or
an at sign between words) SHALL be read as «собака», surrounded by spaces, on
every profile, using the shared `SYMBOLS` table entry. Email addresses and URL
components SHALL keep their existing reading: the email phase consumes their
`@` before the leftover-symbol phase runs.

#### Scenario: Mention in prose reads as a word

- GIVEN the input "Improved composer statistics by @tianyicui"
- WHEN the pipeline processes it with the GigaEdge profile
- THEN the output reads «импровед композер статистикс би собака тианиикуи»
  and contains no `@`

#### Scenario: A lone at sign between words is spoken

- GIVEN the input "связь @user и foo@bar"
- WHEN the pipeline processes it with the Silero Native profile
- THEN the output reads «связь собака юзер и фу собака бар» and contains no
  `@`

#### Scenario: Email address keeps its reading

- GIVEN the input "Пишите на user@example.com."
- WHEN the pipeline processes it with the GigaEdge profile
- THEN the output reads «Пишите на юзер собака экзампл точка ком.» and
  contains no `@`

#### Scenario: TeraTTS profile also reads the sign

- GIVEN the input "by @tianyicui"
- WHEN the pipeline processes it with the TeraTTS profile
- THEN the output reads «by собака tianyicui» and contains no `@`
