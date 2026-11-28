import {
  ChevronDownIcon,
  ChevronUpIcon,
  ForwardIcon,
  PaperclipIcon,
  ReplyAllIcon,
  ReplyIcon,
  TagIcon,
} from "lucide-react"
import { Fragment, useState } from "react"
import { ACCOUNTS, avatarColor, fullDate, initials, longDate } from "./mail"
import type { Message, Named, Thread } from "./mail"
import {
  AttachmentCard,
  Avatar,
  Chip,
  IconButton,
  NameLine,
  PlainButton,
  StarButton,
  cn,
} from "./ui"

export type Reply = "reply" | "replyAll" | "forward"

/** The open thread on its card: subject, who it is between, its labels, the messages (the last
 * one open) and the reply buttons. */
export function ThreadView({
  thread,
  now,
  onStar,
  onReply,
  onClose,
  onNotInDemo,
}: {
  thread: Thread
  now: Date | null
  onStar: () => void
  onReply: (kind: Reply) => void
  onClose: () => void
  onNotInDemo: () => void
}) {
  const me = ACCOUNTS[thread.account].email
  const [opened, setOpened] = useState(
    () => new Set([thread.messages.length - 1])
  )

  return (
    <div
      className="absolute inset-0 overflow-y-auto"
      onClick={(event) => {
        // The page around the card: a click there closes the thread, as in the Mac app.
        if (event.target === event.currentTarget) onClose()
      }}
    >
      <article className="mx-auto mt-4 mb-6 w-[1000px] rounded-sm border border-(--border) bg-(--card-larger) px-20 py-7 [--button-hover:var(--card-larger-accent-stronger)] [--button-ring:var(--border-card)]">
        <div className="flex items-start gap-3">
          <div className="min-w-0 flex-1">
            <h2 className="text-[24px] leading-tight font-semibold text-(--foreground)">
              {thread.subject}
            </h2>
            <NameLine
              names={[
                {
                  label: thread.with.name,
                  email: thread.with.email,
                  then: " to",
                },
                { label: me, email: me, then: "" },
              ]}
              onOpen={onNotInDemo}
              className="mt-1.5 text-[12px] text-(--muted-foreground)"
            />
          </div>
          <StarButton starred={thread.starred} onClick={onStar} />
        </div>
        {thread.label && (
          <div className="mt-3">
            <Chip icon={TagIcon}>{thread.label}</Chip>
          </div>
        )}
        <div className="mt-5">
          {thread.messages.map((message, index) => (
            <MessageView
              key={index}
              thread={thread}
              message={message}
              me={me}
              now={now}
              open={opened.has(index)}
              first={index === 0}
              onNotInDemo={onNotInDemo}
              attachment={
                !message.mine &&
                (index === 0 || index === thread.messages.length - 1)
                  ? thread.attachment
                  : undefined
              }
              onOpen={() =>
                setOpened((all) => {
                  const next = new Set(all)
                  if (next.has(index)) next.delete(index)
                  else next.add(index)
                  return next
                })
              }
            />
          ))}
        </div>
        <div className="mt-[22px] -ml-[3px] flex">
          <IconButton
            icon={ReplyAllIcon}
            label="Reply all (A)"
            onClick={() => onReply("replyAll")}
          />
          <IconButton
            icon={ReplyIcon}
            label="Reply (R)"
            onClick={() => onReply("reply")}
          />
          <IconButton
            icon={ForwardIcon}
            label="Forward (F)"
            onClick={() => onReply("forward")}
          />
        </div>
      </article>
    </div>
  )
}

function MessageView({
  thread,
  message,
  me,
  now,
  open,
  first,
  attachment,
  onOpen,
  onNotInDemo,
}: {
  thread: Thread
  message: Message
  me: string
  now: Date | null
  open: boolean
  first: boolean
  attachment?: string
  onOpen: () => void
  onNotInDemo: () => void
}) {
  const [details, setDetails] = useState(false)
  const from = message.mine ? { name: "me", email: me } : thread.with
  const sent = now && new Date(now.getTime() - message.ago * 60_000)
  const date = sent && longDate(sent, now)
  const mine: Named = { label: me, email: me, then: "" }
  const theirs: Named = {
    label: thread.with.name,
    email: thread.with.email,
    then: "",
  }
  const rows: { label: string; people?: Named[]; text?: string }[] = [
    { label: "from", people: [message.mine ? mine : theirs] },
    { label: "to", people: [message.mine ? theirs : mine] },
    ...(sent ? [{ label: "date", text: fullDate(sent) }] : []),
  ]
  const Chevron = details ? ChevronUpIcon : ChevronDownIcon

  return (
    <section
      className={cn("py-4", !first && "border-t border-(--border-card)")}
    >
      <div
        className="group/line flex cursor-default items-center gap-3"
        onClick={onOpen}
      >
        <Avatar
          initials={message.mine ? "S" : initials(from.name)}
          color={avatarColor(from.email)}
        />
        {open ? (
          <div className="min-w-0 flex-1">
            <div className="flex min-w-0 items-baseline gap-1.5">
              <PlainButton
                flush
                title={from.email}
                onClick={(event) => {
                  event.stopPropagation()
                  onNotInDemo()
                }}
                className="min-w-0 text-[14px] font-semibold text-(--foreground)"
              >
                <span className="truncate">{from.name}</span>
              </PlainButton>
              {!message.mine && (
                <span className="truncate text-[12px] text-(--muted-stronger-foreground)">
                  {from.email}
                </span>
              )}
            </div>
            <div className="flex min-w-0">
              <PlainButton
                flush
                title={details ? "Hide details" : "Show details"}
                onClick={(event) => {
                  event.stopPropagation()
                  setDetails((shown) => !shown)
                }}
                className="min-w-0 gap-1 text-[12px] text-(--muted-stronger-foreground)"
              >
                <span className="truncate">
                  to {message.mine ? thread.with.name : me}
                </span>
                <Chevron className="size-3 shrink-0" strokeWidth={2} />
              </PlainButton>
            </div>
          </div>
        ) : (
          <div className="min-w-0 flex-1">
            <p className="truncate text-[14px] text-(--muted-foreground) group-hover/line:text-(--foreground)">
              {from.name}
            </p>
            <p className="truncate text-[12px] text-(--muted-stronger-foreground)">
              {message.text}
            </p>
          </div>
        )}
        {attachment && (
          <PaperclipIcon
            className="size-[13px] text-(--muted-stronger-foreground)"
            strokeWidth={1.75}
          />
        )}
        <span className="shrink-0 text-[12px] text-(--muted-stronger-foreground)">
          {date}
        </span>
      </div>
      {open && (
        <div className="pl-[46px]">
          {details && (
            <div className="mt-2 grid grid-cols-[auto_1fr] items-baseline gap-x-3 gap-y-1 text-[12px]">
              {rows.map((row) => (
                <Fragment key={row.label}>
                  <span className="text-right text-(--muted-stronger-foreground)">
                    {row.label}
                  </span>
                  {row.people ? (
                    <NameLine
                      names={row.people}
                      addresses
                      onOpen={onNotInDemo}
                      className="text-(--foreground)"
                    />
                  ) : (
                    <span className="text-(--foreground)">{row.text}</span>
                  )}
                </Fragment>
              ))}
            </div>
          )}
          <p className="mt-3 text-[15px] leading-[1.55] text-(--foreground)">
            {message.text}
          </p>
          <p className="mt-6 text-[15px] text-(--foreground)">
            {message.mine ? "Sam" : thread.with.name.split(" ")[0]}
          </p>
          {attachment && (
            <div className="mt-[18px]">
              <p className="mb-2 text-[12px] text-(--muted-stronger-foreground)">
                1 attachment
              </p>
              <AttachmentCard
                name={attachment}
                size="184 KB"
                onClick={onNotInDemo}
              />
            </div>
          )}
        </div>
      )}
    </section>
  )
}
