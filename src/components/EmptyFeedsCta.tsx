import { Button } from '@heroui/react'
import { RiRssLine } from '@remixicon/react'
import { Link } from '@tanstack/react-router'
import { useTranslation } from 'react-i18next'

interface EmptyFeedsCtaProps {
  compact?: boolean
}

export default function EmptyFeedsCta({ compact = false }: EmptyFeedsCtaProps) {
  const { t } = useTranslation('entries')

  if (compact) {
    return (
      <div className="px-2 py-3 text-sm text-foreground-500">
        <p>{t('emptyDescription')}</p>
        <Button as={Link} to="/new_feed" size="sm" color="primary" variant="flat" className="mt-3">
          {t('emptyCta')}
        </Button>
      </div>
    )
  }

  return (
    <div className="flex flex-col items-center justify-center gap-4 py-20 text-center">
      <div className="rounded-full bg-primary/10 p-4 text-primary">
        <RiRssLine size={32} />
      </div>
      <div className="flex flex-col gap-2 max-w-md">
        <h2 className="text-xl font-semibold">{t('emptyTitle')}</h2>
        <p className="text-foreground-500">{t('emptyDescription')}</p>
      </div>
      <Button as={Link} to="/new_feed" color="primary" variant="flat">
        {t('emptyCta')}
      </Button>
    </div>
  )
}
