import { createLazyFileRoute, Link } from '@tanstack/react-router'
import { Input, Spinner, Tabs, Tab } from '@heroui/react'
import { RiSearch2Line, RiCloseCircleFill, RiRssLine } from '@remixicon/react'
import { ReactNode, useEffect, useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'
import MainSectionLayout from '../components/layout/MainSectionLayout'
import EntriesList from '../components/EntriesList'
import { useAppContext } from '../AppContext'
import { fullTextSearch } from '../helpers/searchData'
import { SearchResultsInterface } from '../interfaces'

export const Route = createLazyFileRoute('/search')({
  component: SearchPage,
})

const MIN_CHARS = 3
const DEBOUNCE_MS = 250

type Scope = 'all' | 'feeds' | 'entries'

// Survives navigation so coming back from an entry restores the search.
let lastSession: { query: string; results: SearchResultsInterface; scope: Scope } = {
  query: '',
  results: { feeds: [], entries: [] },
  scope: 'all',
}

const escapeRegExp = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')

function highlight(text: string, query: string): ReactNode {
  if (!query) return text
  const parts = text.split(new RegExp(`(${escapeRegExp(query)})`, 'gi'))
  const q = query.toLowerCase()
  return parts.map((part, i) =>
    part.toLowerCase() === q ? (
      <mark key={i} className="bg-primary/25 text-inherit rounded-sm px-0.5">
        {part}
      </mark>
    ) : (
      part
    ),
  )
}

function SearchPage() {
  const { t } = useTranslation('search')
  const { currentAccount } = useAppContext()
  const [query, setQuery] = useState(lastSession.query)
  const [results, setResults] = useState<SearchResultsInterface>(lastSession.results)
  const [scope, setScope] = useState<Scope>(lastSession.scope)
  const [loading, setLoading] = useState(false)
  const requestId = useRef(0)

  const trimmed = query.trim()
  const searchable = trimmed.length >= MIN_CHARS

  useEffect(() => {
    const id = ++requestId.current

    if (!searchable || !currentAccount?.id) {
      setResults({ feeds: [], entries: [] })
      setLoading(false)
      return
    }

    setLoading(true)
    const timer = setTimeout(async () => {
      const result = await fullTextSearch(trimmed, currentAccount.id)
      if (id !== requestId.current) return // a newer search superseded this one
      setResults({ feeds: result?.feeds ?? [], entries: result?.entries ?? [] })
      setLoading(false)
    }, DEBOUNCE_MS)

    return () => clearTimeout(timer)
  }, [trimmed, searchable, currentAccount?.id])

  useEffect(() => {
    lastSession = { query, results, scope }
  }, [query, results, scope])

  const feeds = results.feeds
  const entries = results.entries ?? []
  const total = feeds.length + entries.length
  const showFeeds = scope !== 'entries' && feeds.length > 0
  const showEntries = scope !== 'feeds' && entries.length > 0

  return (
    <MainSectionLayout>
      <div className="flex flex-col max-w-(--content-width) mx-auto px-4 pb-16">
        <div className="pt-8 pb-4">
          <h1 className="text-3xl pt-2 font-bold">{t('title')}</h1>
          <h2 className="pt-1 pb-4">{t('subtitle')}</h2>
          <Input
            autoFocus
            size="lg"
            radius="lg"
            variant="bordered"
            value={query}
            onValueChange={setQuery}
            placeholder={t('placeholder')}
            aria-label={t('title')}
            startContent={<RiSearch2Line size={20} className="text-foreground-400" />}
            endContent={
              loading ? (
                <Spinner size="sm" />
              ) : query ? (
                <button
                  type="button"
                  aria-label={t('clear')}
                  className="text-foreground-400 hover:text-foreground"
                  onClick={() => setQuery('')}
                >
                  <RiCloseCircleFill size={18} />
                </button>
              ) : null
            }
            onKeyDown={(e) => {
              if (e.key === 'Escape') setQuery('')
            }}
          />
        </div>

        {searchable && total > 0 && (
          <div className="flex items-center justify-between gap-2 pb-4">
            <Tabs
              size="sm"
              selectedKey={scope}
              onSelectionChange={(k) => setScope(k as Scope)}
              aria-label={t('title')}
            >
              <Tab key="all" title={`${t('all')} (${total})`} />
              <Tab key="entries" title={`${t('entries')} (${entries.length})`} />
              <Tab key="feeds" title={`${t('feeds')} (${feeds.length})`} />
            </Tabs>
          </div>
        )}

        {!searchable ? (
          <div className="flex flex-col items-center gap-2 py-20 text-center text-foreground-500">
            <RiSearch2Line size={40} className="opacity-40" />
            <p>{trimmed.length === 0 ? t('hint') : t('minChars', { count: MIN_CHARS })}</p>
          </div>
        ) : !loading && total === 0 ? (
          <div className="flex flex-col items-center gap-2 py-20 text-center text-foreground-500">
            <RiSearch2Line size={40} className="opacity-40" />
            <p>{t('noResultsFor', { query: trimmed })}</p>
          </div>
        ) : (
          <div className="flex flex-col gap-8">
            {showFeeds && (
              <section>
                <h3 className="text-sm font-semibold uppercase tracking-wide text-foreground-500 pb-2">
                  {t('feeds')}
                </h3>
                <ul className="flex flex-col gap-2">
                  {feeds.map((feed) => (
                    <li key={feed.id}>
                      <Link
                        to="/feeds/$feedId"
                        params={{ feedId: feed.id!.toString() }}
                        className="flex items-center gap-3 rounded-xl border border-divider bg-content1 px-4 py-3 hover:bg-content2 transition-colors"
                      >
                        {feed.icon ? (
                          <img src={feed.icon} alt="" className="w-6 h-6 rounded object-contain shrink-0" />
                        ) : (
                          <RiRssLine size={24} className="text-foreground-400 shrink-0" />
                        )}
                        <div className="min-w-0">
                          <p className="font-medium line-clamp-1">{highlight(feed.title, trimmed)}</p>
                          {feed.description && (
                            <p className="text-sm text-foreground-500 line-clamp-1">
                              {highlight(feed.description, trimmed)}
                            </p>
                          )}
                        </div>
                      </Link>
                    </li>
                  ))}
                </ul>
              </section>
            )}

            {showEntries && (
              <section>
                <h3 className="text-sm font-semibold uppercase tracking-wide text-foreground-500 pb-2">
                  {t('entries')}
                </h3>
                <EntriesList entries={entries} header={true} hideEndMessage />
                {entries.length >= 50 && (
                  <p className="text-center text-xs text-foreground-500 pt-4">{t('refine')}</p>
                )}
              </section>
            )}
          </div>
        )}
      </div>
    </MainSectionLayout>
  )
}
